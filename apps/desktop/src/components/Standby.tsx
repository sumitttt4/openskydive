import {useEffect,useRef,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {listenEvent,isTauriRuntime} from "../tauriApi"
import {SpeechGate,pcm64} from "../live"

export function wakeDraft(text:string){
  const match=/^hey[,.!\s]+sky[\s-]*dive\b[,!.?:\s-]*(.*)$/i.exec(text.trim())
  return match?match[1].trim():null
}

async function openMic(device:string){
  const audio={channelCount:1,echoCancellation:true,noiseSuppression:true,autoGainControl:true}
  if(!device||device==="default")return navigator.mediaDevices.getUserMedia({audio})
  const find=async()=>(await navigator.mediaDevices.enumerateDevices()).filter(d=>
    d.kind==="audioinput" && !["default","communications"].includes(d.deviceId)
    && d.label.replace(/ \([0-9a-f]{4}:[0-9a-f]{4}\)$/i,"").trim().toLowerCase()===device.trim().toLowerCase())
  let matches=await find()
  if(!matches.length){
    // Permission reveals device labels. No audio from this stream enters the recognizer.
    const probe=await navigator.mediaDevices.getUserMedia({audio})
    try{matches=await find()}finally{probe.getTracks().forEach(t=>t.stop())}
  }
  if(matches.length!==1)throw Error("device")
  return navigator.mediaDevices.getUserMedia({audio:{...audio,deviceId:{exact:matches[0].deviceId}}})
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
    let pending:Float32Array|undefined
    const gate=new SpeechGate(25)
    const until=Date.now()+15*60000
    const end=(message="")=>{
      if(closed)return
      closed=true
      clearTimeout(timer);clearTimeout(followup);clearTimeout(watchdog)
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
      setHint("Transcribing on this PC…")
      try{
        const text=(await invoke<string>("standby_transcribe",{pcm:pcm64(samples)})).trim()
        if(closed||Date.now()>=until){end();return}
        if(/^stop listening[.!?]*$/i.test(text)){end();return}
        const request=wakeDraft(text)
        const task=request??(awake?text:"")
        if(/^(stop|cancel|stop listening)[.!?]*$/i.test(task)){end();return}
        if(task){end();latest.current(task);return}
        if(request===""||awake){
          awake=true
          setHint("I’m listening. Say your task now.")
          clearTimeout(followup)
          followup=setTimeout(()=>{
            if(closed||working||gate.voiced)return
            awake=false;setHint("Listening for “Hey Skydive” again.")
          },8000)
        }else setHint(text?"Speech heard. Try “Hey Skydive” again.":"No words detected. Check your mic.")
      }catch{
        end("Couldn’t transcribe. Test your local speech model in Diagnostics.")
      }finally{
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
      mic=await openMic(device)
      if(closed){mic.getTracks().forEach(t=>t.stop());return}
      mic.getAudioTracks()[0].onended=()=>end("Microphone disconnected. Select a device in Voice.")
      node=new AudioWorkletNode(ctx,"live-mic")
      node.onprocessorerror=()=>end("Audio stopped. Restart standby.")
      node.port.onmessage=({data})=>{
        if(closed)return
        if(Date.now()>=until){end();return}
        const samples=gate.push(data.frame)
        if(gate.voiced===4&&!working){received=true;setHint("Hearing speech…")}
        if(!samples)return
        if(working){
          // Keep the next phrase while the local recognizer processes the wake word.
          if(pending)end("Too many phrases. Restart standby and try again.")
          else pending=samples
        }else void recognize(samples)
      }
      ctx.createMediaStreamSource(mic).connect(node).connect(ctx.destination)
      setHint("Listening for “Hey Skydive”")
      watchdog=setTimeout(()=>{if(!closed&&!received)setHint("No speech yet. Check your microphone in Voice.")},12000)
    }catch(e){
      end(e instanceof Error&&e.message==="device"?"Selected microphone unavailable. Choose System default in Voice.":"Could not open the microphone. Check Windows permissions.")
    }
  }
  if(!on&&!available&&!hint)return null
  return <div className="standbyPanel">
    <button className="osLink" disabled={!on&&!available} aria-pressed={on} title="Say Hey Skydive, then your task. Opens a draft only." onClick={()=>on?session.current?.():void start()}>{on?"Stop standby mic":"Hey Skydive · standby"}</button>
    {hint&&<p role="status">{hint}</p>}
    {on&&<small>Local mic · 15 min max<br/>Say your task after the wake phrase. Review before running.</small>}
  </div>
}
