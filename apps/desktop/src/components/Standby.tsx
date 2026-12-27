import {openMic} from "../microphone"
import {useEffect,useRef,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {listenEvent,isTauriRuntime} from "../tauriApi"
import {SpeechGate,pcm64} from "../live"
import {afterWake,wakeName} from "../wakeName"

export const wakeDraft=(text:string)=>afterWake(text)

// The name comes first, so three seconds are enough to know whether speech is for us.
// Checking only that keeps background talk from using the processor.
const NAME_SAMPLES=3*16000
// After a task, the next one needs no name for this long.
const FOLLOW_UP_MS=15000
const FAREWELL=/^(no|nope|nothing|no thanks?|thanks?|thank you|that's all|that is all|that's it|i'm done|bye|goodbye|okay|ok)[.!,\s]*(thanks?|thank you)?[.!\s]*$/i

// Speech is only transcribed on this PC here. keepOn stays on and starts again after each task.
export function Standby({available,draft,device="default",onActive,keepOn=false,followUp=""}:{available:boolean,/** The voice task that just ended. */followUp?:string,keepOn?:boolean,draft:(s:string)=>void,device?:string,onActive?:(value:boolean)=>void}){
  const [on,setOn]=useState(false)
  const [hint,setHint]=useState("")
  const session=useRef<(()=>void)|null>(null)
  // Set when the user or an error stopped it, so keepOn does not switch the mic back on.
  const halted=useRef(false)
  const answered=useRef(followUp)
  const failures=useRef(0)
  const latest=useRef(draft)
  latest.current=draft
  useEffect(()=>{
    const end=()=>{halted.current=true;session.current?.()}
    const off=listenEvent<null>("standby://stop",end)
    window.addEventListener("pagehide",end)
    return ()=>{window.removeEventListener("pagehide",end);end();void off.then(fn=>fn()).catch(()=>{})}
  },[device])
  useEffect(()=>{if(!available)session.current?.()},[available])
  useEffect(()=>{halted.current=false;if(!keepOn)session.current?.()},[keepOn])
  useEffect(()=>{
    if(!keepOn||!available||on||halted.current)return
    const wait=setTimeout(()=>void start(),800)
    return ()=>clearTimeout(wait)
  // eslint-disable-next-line react-hooks/exhaustive-deps
  },[keepOn,available,on])
  async function start(){
    if(!available||session.current||!isTauriRuntime())return
    const next=keepOn&&!!followUp&&answered.current!==followUp
    answered.current=followUp
    let mic:MediaStream|undefined,node:AudioWorkletNode|undefined,ctx:AudioContext|undefined
    let closed=false,working=false,awake=next,received=false
    let followup:ReturnType<typeof setTimeout>|undefined
    let watchdog:ReturnType<typeof setTimeout>|undefined
    let transcriptionTimer:ReturnType<typeof setTimeout>|undefined
    let pending:Float32Array|undefined
    const gate=new SpeechGate(25)
    const until=keepOn?Infinity:Date.now()+15*60000
    const end=(message="",halt=!!message)=>{
      if(closed)return
      closed=true
      // Kept on, one failure is no reason to stop listening for good. Several in a row are.
      if(halt&&(!keepOn||!message||++failures.current>=3))halted.current=true
      clearTimeout(transcriptionTimer);clearTimeout(timer);clearTimeout(followup);clearTimeout(watchdog)
      pending=undefined
      mic?.getTracks().forEach(track=>track.stop())
      if(node){node.port.onmessage=null;node.disconnect()}
      void ctx?.close()
      session.current=null
      setOn(false);onActive?.(false);setHint(message)
    }
    const timer=keepOn?undefined:setTimeout(()=>end("Standby ended after 15 minutes."),15*60000)
    session.current=end
    setOn(true);onActive?.(true);setHint("Starting local mic…")
    const waitForTask=(ms:number)=>{
      clearTimeout(followup)
      followup=setTimeout(()=>{
        if(closed||working||gate.voiced>=4)return
        awake=false;setHint(keepOn?`Listening for “Hey ${wakeName()}”`:`Listening for “Hey ${wakeName()}” again.`)
      },ms)
    }
    async function recognize(samples:Float32Array){
      working=true
      transcriptionTimer=setTimeout(()=>end("Local speech timed out. Test the speech model in Diagnostics."),30000)
      if(awake)setHint("On it…")
      const hear=async(part:Float32Array)=>{
        const said=(await invoke<string>("standby_transcribe",{pcm:pcm64(part)})).trim()
        failures.current=0
        return said
      }
      try{
        const long=!awake&&samples.length>NAME_SAMPLES
        let text=await hear(long?samples.subarray(0,NAME_SAMPLES):samples)
        if(closed||Date.now()>=until){end();return}
        if(long&&wakeDraft(text)!==null){
          setHint("On it…")
          text=await hear(samples)
          if(closed||Date.now()>=until){end();return}
        }
        if(/^stop listening[.!?]*$/i.test(text)){end("",true);return}
        const request=wakeDraft(text)
        if(awake&&request===null&&(!text||FAREWELL.test(text))&&next){
          if(text){awake=false;clearTimeout(followup);setHint(`Listening for “Hey ${wakeName()}”`)}
          else waitForTask(6000)
          return
        }
        const task=request??(awake?text:"")
        if(/^(stop|cancel|stop listening)[.!?]*$/i.test(task)){end("",true);return}
        if(task){end();latest.current(task);return}
        if(request===""){
          awake=true
          setHint("I’m listening. Say your task now.")
          waitForTask(8000)
        }else {
          awake=false
          clearTimeout(followup)
          // Kept on, other people talking is normal and not worth a message.
          setHint(keepOn?`Listening for “Hey ${wakeName()}”`:text?`Speech heard. Try “Hey ${wakeName()}” again.`:`No words detected. Say “Hey ${wakeName()}” again.`)
        }
      }catch{
        end("Couldn’t transcribe. Test your local speech model in Diagnostics.")
      }finally{
        clearTimeout(transcriptionTimer)
        working=false
        const next=pending
        pending=undefined
        if(next&&!closed)void recognize(next)
      }
    }
    try{
      ctx=new AudioContext({sampleRate:16000})
      await ctx.resume()
      if(closed)return
      await ctx.audioWorklet.addModule("/live-mic.js")
      if(closed)return
      mic=await openMic(device,()=>closed)
      if(closed){mic.getTracks().forEach(t=>t.stop());return}
      mic.getAudioTracks()[0].onended=()=>end("Microphone disconnected. Select a device in Voice.")
      node=new AudioWorkletNode(ctx,"live-mic")
      node.onprocessorerror=()=>end("Audio stopped. Restart standby.")
      node.port.onmessage=({data})=>{
        if(closed)return
        if(Date.now()>=until){end();return}
        const wasHearing=gate.voiced>=4
        const samples=gate.push(data.frame)
        if(gate.overflow){end("Speech lasted too long. Check background noise and restart standby.",!keepOn);return}
        if(gate.voiced===4&&gate.detected&&!working){received=true;if(!keepOn)setHint("Hearing speech…")}
        if(!samples){
          if(wasHearing&&!gate.voiced&&!working){
            awake=false
            clearTimeout(followup)
            setHint(`Steady background noise detected. Say “Hey ${wakeName()}” again.`)
          }
          return
        }
        if(working){
          // Keep the next phrase while the local recognizer processes the wake word.
          if(pending)end("Too many phrases. Restart standby and try again.",!keepOn)
          else pending=samples
        }else void recognize(samples)
      }
      ctx.createMediaStreamSource(mic).connect(node).connect(ctx.destination)
      if(awake){setHint("What next? Just say it.");waitForTask(FOLLOW_UP_MS)}
      else setHint(`Listening for “Hey ${wakeName()}”`)
      watchdog=setTimeout(()=>{if(!closed&&!received&&!working)setHint("No speech yet. Check your microphone in Voice.")},12000)
    }catch(e){
      end(e instanceof Error&&e.message.startsWith("Selected microphone")?e.message:"Could not open the microphone. Check Windows permissions.")
    }
  }
  if(!on&&!available&&!hint)return null
  return <div className="standbyPanel">
    <button className="osLink" disabled={!on&&!available} aria-pressed={on} title={`Say Hey ${wakeName()}, then your task.${keepOn?"":" Opens a draft only."}`} onClick={()=>{
      if(on){halted.current=true;session.current?.()}else{halted.current=false;void start()}}}>{on?"Stop standby mic":`Hey ${wakeName()} · standby`}</button>
    {hint&&<p role="status">{hint}</p>}
    {on&&(keepOn?<small>The mic stays on. Speech is recognized on this PC.</small>:<small>Local mic · 15 min max<br/>Say your task after the wake phrase. Review before running.</small>)}
  </div>
}
