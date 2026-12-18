import {openMic} from "../microphone"
import {useEffect,useRef,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {listenEvent,isTauriRuntime} from "../tauriApi"
import {SpeechGate,pcm64} from "../live"

export function wakeDraft(text:string){
  const match=/^hey[,.!\s]+sky[\s-]*dive\b[,!.?:\s-]*(.*)$/i.exec(text.trim())
  return match?match[1].trim():null
}

// Only local transcription and draft creation are permitted in standby.
export function Standby({available,draft,device="default",onActive}:{available:boolean,draft:(s:string)=>void,device?:string,onActive?:(value:boolean)=>void}){
  const [on,setOn]=useState(false)
  const [hint,setHint]=useState("")
  const session=useRef<(()=>void)|null>(null)
  const latest=useRef(draft)
  latest.current=draft
  useEffect(()=>{
    const end=()=>session.current?.()
    const off=listenEvent<null>("standby://stop",end)
    window.addEventListener("pagehide",end)
    return ()=>{window.removeEventListener("pagehide",end);end();void off.then(fn=>fn()).catch(()=>{})}
  },[device])
  useEffect(()=>{if(!available)session.current?.()},[available])
  async function start(){
    if(!available||session.current||!isTauriRuntime())return
    let mic:MediaStream|undefined,node:AudioWorkletNode|undefined,ctx:AudioContext|undefined
    let closed=false,working=false,awake=false,received=false
    let followup:ReturnType<typeof setTimeout>|undefined
    let watchdog:ReturnType<typeof setTimeout>|undefined
    let transcriptionTimer:ReturnType<typeof setTimeout>|undefined
    let pending:Float32Array|undefined
    const gate=new SpeechGate(25)
    const until=Date.now()+15*60000
    const end=(message="")=>{
      if(closed)return
      closed=true
      clearTimeout(transcriptionTimer);clearTimeout(timer);clearTimeout(followup);clearTimeout(watchdog)
      pending=undefined
      mic?.getTracks().forEach(track=>track.stop())
      if(node){node.port.onmessage=null;node.disconnect()}
      void ctx?.close()
      session.current=null
      setOn(false);onActive?.(false);setHint(message)
    }
    const timer=setTimeout(()=>end("Standby ended after 15 minutes."),15*60000)
    session.current=end
    setOn(true);onActive?.(true);setHint("Starting local mic…")
    async function recognize(samples:Float32Array){
      working=true
      transcriptionTimer=setTimeout(()=>end("Local speech timed out. Test the speech model in Diagnostics."),30000)
      setHint("Transcribing on this PC…")
      try{
        const text=(await invoke<string>("standby_transcribe",{pcm:pcm64(samples)})).trim()
        if(closed||Date.now()>=until){end();return}
        if(/^stop listening[.!?]*$/i.test(text)){end();return}
        const request=wakeDraft(text)
        const task=request??(awake?text:"")
        if(/^(stop|cancel|stop listening)[.!?]*$/i.test(task)){end();return}
        if(task){end();latest.current(task);return}
        if(request===""){
          awake=true
          setHint("I’m listening. Say your task now.")
          clearTimeout(followup)
          followup=setTimeout(()=>{
            if(closed||working||gate.voiced>=4)return
            awake=false;setHint("Listening for “Hey Skydive” again.")
          },8000)
        }else {
          awake=false
          clearTimeout(followup)
          setHint(text?"Speech heard. Try “Hey Skydive” again.":"No words detected. Say “Hey Skydive” again.")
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
        if(gate.overflow){end("Speech lasted too long. Check background noise and restart standby.");return}
        if(gate.voiced===4&&gate.detected&&!working){received=true;setHint("Hearing speech…")}
        if(!samples){
          if(wasHearing&&!gate.voiced&&!working){
            awake=false
            clearTimeout(followup)
            setHint("Steady background noise detected. Say “Hey Skydive” again.")
          }
          return
        }
        if(working){
          // Keep the next phrase while the local recognizer processes the wake word.
          if(pending)end("Too many phrases. Restart standby and try again.")
          else pending=samples
        }else void recognize(samples)
      }
      ctx.createMediaStreamSource(mic).connect(node).connect(ctx.destination)
      setHint("Listening for “Hey Skydive”")
      watchdog=setTimeout(()=>{if(!closed&&!received&&!working)setHint("No speech yet. Check your microphone in Voice.")},12000)
    }catch(e){
      end(e instanceof Error&&e.message.startsWith("Selected microphone")?e.message:"Could not open the microphone. Check Windows permissions.")
    }
  }
  if(!on&&!available&&!hint)return null
  return <div className="standbyPanel">
    <button className="osLink" disabled={!on&&!available} aria-pressed={on} title="Say Hey Skydive, then your task. Opens a draft only." onClick={()=>on?session.current?.():void start()}>{on?"Stop standby mic":"Hey Skydive · standby"}</button>
    {hint&&<p role="status">{hint}</p>}
    {on&&<small>Local mic · 15 min max<br/>Say your task after the wake phrase. Review before running.</small>}
  </div>
}
