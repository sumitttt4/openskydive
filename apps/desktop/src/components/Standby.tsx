import {openMic} from "../microphone"
import {useEffect,useLayoutEffect,useRef,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {listenEvent,isTauriRuntime} from "../tauriApi"
import {SpeechGate,pcm64} from "../live"
import {afterWake,wakeName} from "../wakeName"

export const wakeDraft=(text:string)=>afterWake(text)

// The name comes first, so three seconds are enough to know whether speech is for us.
// Checking only that keeps background talk from using the processor.
const NAME_SAMPLES=3*16000
interface StandbyProps {
  available:boolean
  keepOn?:boolean
  name?:string
  onHalt?:()=>void
  activeRun?:string
  muted?:string
  drive?:boolean
  device?:string
  draft:(task:string)=>void
  onActive?:(active:boolean)=>void
  onPartial?:(text:string)=>void
}

// One local capture stream spans idle time, commands, task execution and replies.
export function Standby({available,draft,device="default",onActive,onPartial,keepOn=false,
  name=wakeName(),onHalt,activeRun="",muted="",drive=false}:StandbyProps){
  const context=useRef({activeRun,muted,drive})
  const reset=useRef<(()=>void)|null>(null)
  useLayoutEffect(()=>{
    context.current={activeRun,muted,drive}
    reset.current?.()
  },[activeRun,muted,name,drive])
  const [on,setOn]=useState(false)
  const [hint,setHint]=useState("")
  const session=useRef<(()=>void)|null>(null)
  // Set when the user or an error stopped it, so keepOn does not switch the mic back on.
  const halted=useRef(false)
  const [retry,setRetry]=useState(0)
  const failures=useRef(0)
  const latest=useRef({draft,onPartial,onHalt,keepOn})
  latest.current={draft,onPartial,onHalt,keepOn}
  function halt(){
    halted.current=true
    clearTimeout(restart.current)
    session.current?.()
    setRetry(0);setHint("")
    if(latest.current.keepOn)latest.current.onHalt?.()
  }
  const restart=useRef<ReturnType<typeof setTimeout>|undefined>(undefined)
  useEffect(()=>{
    const end=()=>{
      halted.current=true
      clearTimeout(restart.current)
      session.current?.()
    }
    const off=listenEvent<null>("standby://stop",halt)
    const hidden=listenEvent<null>("standby://hidden",()=>{
      if(!latest.current.keepOn)end()
    })
    window.addEventListener("pagehide",end)
    return ()=>{
      window.removeEventListener("pagehide",end)
      session.current?.()
      for(const sub of [off,hidden])void sub.then(fn=>fn()).catch(()=>{})
    }
  },[device])
  useLayoutEffect(()=>{if(!available)session.current?.()},[available])
  useLayoutEffect(()=>{halted.current=false;session.current?.();setRetry(0);setHint("")},[keepOn])
  useEffect(()=>{
    if(!keepOn||!available||on||halted.current)return
    restart.current=setTimeout(()=>{
      if(!halted.current)void start()
    },failures.current ? Math.min(30000,1000*2**Math.min(5,failures.current-1)) : 200)
    return ()=>clearTimeout(restart.current)
  // eslint-disable-next-line react-hooks/exhaustive-deps
  },[keepOn,available,on,device,retry])
  async function start(){
    if(!available||session.current)return
    if(!isTauriRuntime()){setHint("Open the Windows app to use standby.");return}
    let epoch=0
    let mic:MediaStream|undefined,node:AudioWorkletNode|undefined,ctx:AudioContext|undefined
    let closed=false,working=false,awake=false,lastFrame=0
    let followup:ReturnType<typeof setTimeout>|undefined
    let unlock:(()=>void)|undefined
    let watchdog:ReturnType<typeof setTimeout>|undefined
    let transcriptionTimer:ReturnType<typeof setTimeout>|undefined
    let pending:Float32Array|undefined
    // Allow a short pause inside a command. At 20 ms per frame this
    // leaves 440 ms of trailing silence for the local recognizer.
    const gate=new SpeechGate(22)
    const until=keepOn?Infinity:Date.now()+15*60000
    const end=(message="")=>{
      if(closed)return
      closed=true
      reset.current=null
      latest.current.onPartial?.("")
      // Recover from device changes, sleep and temporary recognizer failures.
      // Permission denial and explicit stops always require user action.
      if(keepOn&&message&&!halted.current){
        ++failures.current
        setRetry(n=>n+1)
        message+=" Retrying…"
      }
      unlock?.()
      if(ctx)ctx.onstatechange=null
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
    setRetry(0);setOn(true);onActive?.(true);setHint("Starting local mic…")
    watchdog=setTimeout(()=>end("Microphone startup timed out. Check permission in Voice & Hotkey."),12000)
    const waitForTask=(ms:number)=>{
      clearTimeout(followup)
      followup=setTimeout(()=>{
        if(closed||working||gate.voiced>=4)return
        awake=false;setHint(keepOn?idle():`Listening for “Hey ${wakeName()}” again.`)
      },ms)
    }
    const idle=()=>context.current.activeRun
      ? "Working · Say “Hey "+wakeName()+", stop task” or “Hey "+wakeName()+", instead…”"
      : "Listening for “Hey "+wakeName()+"”"
    let previewing=false,probed=0,matched=false
    let opening:Promise<boolean>|undefined
    const clearPreview=()=>{
      probed=0;matched=false;opening=undefined;latest.current.onPartial?.("")
    }
    // One bounded, best-effort decode at a time. A preview can never submit a task.
    async function preview(){
      const frames=gate.frames
      if(previewing||working||gate.quiet||gate.voiced<35||frames.length-probed<30||
        frames.length>(matched||awake?350:150))return
      previewing=true
      probed=frames.length
      const pcm=new Float32Array(frames.length*320)
      frames.forEach((frame,i)=>pcm.set(frame,320*i))
      try{
        const said=await invoke<string>("standby_transcribe",{pcm:pcm64(pcm),preview:true})
        if(closed||gate.frames!==frames||!said)return
        const request=wakeDraft(said)
        const task=request??(awake?said.trim():"")
        if(!task)return
        matched=true
        latest.current.onPartial?.(task)
        if(context.current.drive&&!context.current.activeRun&&!opening&&request&&
            /^(?:open|launch)\s+.+\s+(and|then)\b/i.test(request)){
          opening=invoke<boolean>("standby_open",{text:request}).catch(()=>false)
          void opening.then(opened=>{
            if(opened&&!closed&&gate.frames===frames)setHint("App opened · keep speaking")
          })
        }
      }catch{/* Final recognition still gets the full recording. */}
      finally{previewing=false}
    }
    function sync(){
      ++epoch
      pending=undefined;gate.reset();clearPreview()
      clearTimeout(followup)
      awake=false
      const {muted}=context.current
      setHint(muted?muted+" · listening resumes automatically":idle())
    }
    async function recognize(samples:Float32Array,launch?:Promise<boolean>,heardName=false){
      const ticket=epoch
      const stale=()=>closed||ticket!==epoch
      const runId=context.current.activeRun
      working=true
      transcriptionTimer=setTimeout(()=>end("Local speech timed out. Test the speech model in Diagnostics."),30000)
      setHint(awake?"Transcribing task…":"Checking wake phrase…")
      const hear=async(part:Float32Array)=>{
        const said=(await invoke<string>("standby_transcribe",{pcm:pcm64(part)})).trim()
        if(!stale())failures.current=0
        return said
      }
      try{
        const long=!awake&&!heardName&&samples.length>NAME_SAMPLES
        let text=await hear(long?samples.subarray(0,NAME_SAMPLES):samples)
        if(stale())return
        if(Date.now()>=until){end();return}
        if(long&&wakeDraft(text)!==null){
          setHint("On it…")
          text=await hear(samples)
          if(stale())return
          if(Date.now()>=until){end();return}
        }
        if(!keepOn&&/^stop listening[.!?]*$/i.test(text)){halt();return}
        const request=wakeDraft(text)
        const task=request??(awake?text:"")
        if(/^stop listening[.!?]*$/i.test(task)){halt();return}
        if(task&&keepOn&&runId){
          awake=false;clearTimeout(followup)
          const applied=await invoke<boolean>("standby_change",{runId,text:task}).catch(()=>false)
          if(!stale())setHint(applied?"Heard you · "+idle():"No change made. Say “Hey "+wakeName()+", instead…” or “stop task”.")
          return
        }
        if(/^(stop|cancel|stop task|cancel task|never mind)[.!?]*$/i.test(task)){
          if(keepOn)sync()
          else halt()
          return
        }
        if(task){
          if(launch)await launch
          if(stale())return
          if(keepOn)sync()
          else end()
          latest.current.draft(task)
          return
        }
        if(request===""){
          awake=true
          setHint("I’m listening. Say your task now.")
          waitForTask(8000)
        }else {
          awake=false
          clearTimeout(followup)
          // Kept on, other people talking is normal and not worth a message.
          setHint(keepOn?idle():text?`Speech heard. Try “Hey ${wakeName()}” again.`:`No words detected. Say “Hey ${wakeName()}” again.`)
        }
      }catch{
        if(!stale())end("Couldn’t transcribe. Test your local speech model in Diagnostics.")
      }finally{
        clearTimeout(transcriptionTimer)
        working=false
        const next=pending
        pending=undefined
        if(next&&!closed)void recognize(next)
      }
    }
    try{
      // Give WebView2 a live session to preserve while minimized. Release the
      // lock and all device resources together on stop, failure or page unload.
      if(keepOn&&navigator.locks){
        const lifetime=new Promise<void>(resolve=>{unlock=resolve})
        void navigator.locks.request("openskydive-standby",()=>lifetime).catch(()=>{})
      }
      ctx=new AudioContext({sampleRate:16000})
      ctx.onstatechange=()=>{
        if(!closed&&keepOn&&ctx?.state==="suspended")void ctx.resume().catch(()=>{})
      }
      await ctx.resume()
      if(closed)return
      await ctx.audioWorklet.addModule("/live-mic.js")
      if(closed)return
      mic=await openMic(device,()=>closed)
      if(closed){mic.getTracks().forEach(t=>t.stop());return}
      const track=mic.getAudioTracks()[0]
      if(!track||track.readyState==="ended"){end("Microphone disconnected. Select a device in Voice & Hotkey.");return}
      track.onended=()=>end("Microphone disconnected. Select a device in Voice & Hotkey.")
      node=new AudioWorkletNode(ctx,"live-mic")
      node.onprocessorerror=()=>end("Audio stopped. Restart standby.")
      node.port.onmessage=({data})=>{
        if(closed)return
        if(Date.now()>=until){end();return}
        lastFrame=Date.now()
        if(context.current.muted)return
        const wasHearing=gate.voiced>=4
        const samples=gate.push(data.frame)
        if(gate.overflow){end("Speech lasted too long. Check background noise and restart standby.");return}
        if(gate.voiced===4&&gate.detected&&!working)setHint("Hearing speech…")
        if(!samples){
          if(keepOn&&!previewing&&!working&&gate.voiced>=35&&gate.frames.length-probed>=30)void preview()
          if(wasHearing&&!gate.voiced&&!working){
            clearPreview()
            awake=false
            clearTimeout(followup)
            setHint(`Steady background noise detected. Say “Hey ${wakeName()}” again.`)
          }
          return
        }
        const launch=opening,heardName=matched
        clearPreview()
        if(working){
          // Keep the next phrase while the local recognizer processes the wake word.
          if(pending)end("Too many phrases. Restart standby and try again.")
          else pending=samples
        }else void recognize(samples,launch,heardName)
      }
      ctx.createMediaStreamSource(mic).connect(node).connect(ctx.destination)
      reset.current=sync
      sync()
      // Silence still produces frames. Detect a stalled worklet, not a quiet room.
      clearTimeout(watchdog)
      lastFrame=Date.now()
      const checkFrames=()=>{
        if(closed)return
        if(Date.now()-lastFrame>=4000){end("Audio stopped. Check your microphone in Voice & Hotkey.");return}
        watchdog=setTimeout(checkFrames,2000)
      }
      watchdog=setTimeout(checkFrames,4000)
    }catch(e){
      const denied=e instanceof Error&&e.name==="NotAllowedError"
      if(denied)halted.current=true
      end(e instanceof Error&&e.message.startsWith("Selected microphone")?e.message:
        denied?"Microphone access denied. Allow it in Windows Settings, then retry.":"Could not open the microphone. Check Windows permissions.")
    }
  }
  if(!on&&!available&&!hint)return null
  return <div className="standbyPanel" data-active={on}>
    <div className="standbyState"><i aria-hidden="true"/>{on?"Standby mic on":"Standby mic off"}</div>
    <button type="button" className="osLink" disabled={!on&&!available&&!retry} aria-pressed={on} title={`Say Hey ${wakeName()}, then your task.${keepOn?"":" Opens a draft only."}`} onClick={()=>{
      if(on||retry){halt()}else{halted.current=false;failures.current=0;void start()}}}>{on?"Stop standby mic":retry?"Stop retrying":`Hey ${wakeName()} · standby`}</button>
    {hint&&<p role="status">{hint}</p>}
    {on&&(keepOn?<small>Say “Hey {wakeName()}, stop listening” to turn off.</small>:<small>Local speech · draft only · 15 min max</small>)}
  </div>
}
