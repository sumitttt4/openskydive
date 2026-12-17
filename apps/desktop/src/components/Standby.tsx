import {useEffect,useRef,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {listenEvent,isTauriRuntime} from "../tauriApi"
import {SpeechGate,pcm64} from "../live"

export function wakeDraft(text:string){
 const match=/^hey[ ,]+skydive\b[,!.?:\s-]*(.*)$/i.exec(text.trim())
 return match?match[1].trim():null
}

// A short local listening session. No path from this component to execution.
export function Standby({available,draft}:{available:boolean,draft:(s:string)=>void}){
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
 },[])
 useEffect(()=>{if(!available)session.current?.()},[available])
 async function start(){
   if(!available||session.current||!isTauriRuntime())return
   let mic:MediaStream|undefined,node:AudioWorkletNode|undefined,ctx:AudioContext|undefined
   let closed=false,working=false
   const gate=new SpeechGate(20)
   const until=Date.now()+15*60000
   const end=()=>{
     if(closed)return
     closed=true
     clearTimeout(timer)
     mic?.getTracks().forEach(track=>track.stop())
     node?.disconnect()
     void ctx?.close()
     session.current=null
     setOn(false);setHint("")
   }
   const timer=setTimeout(end,15*60000)
   session.current=end
   setOn(true);setHint("Starting local mic…")
   try{
     ctx=new AudioContext({sampleRate:16000})
     await ctx.resume()
     if(closed)return
     await ctx.audioWorklet.addModule("/live-mic.js")
     if(closed)return
     mic=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1,echoCancellation:true,noiseSuppression:true}})
     if(closed){mic.getTracks().forEach(t=>t.stop());return}
     mic.getAudioTracks()[0].onended=end
     node=new AudioWorkletNode(ctx,"live-mic")
     node.port.onmessage=async({data})=>{
       if(closed||working)return
       if(Date.now()>=until){end();return}
       const samples=gate.push(data.frame)
       if(!samples)return
       working=true
       try{
         const text=await invoke<string>("standby_transcribe",{pcm:pcm64(samples)})
         if(closed)return
         const request=wakeDraft(text)
         if(request!==null){end();latest.current(request)}
         else if(/^stop listening[.!?]*$/i.test(text.trim()))end()
       }catch{if(!closed){end();setHint("Check local speech setup.")}}
       finally{working=false}
     }
     ctx.createMediaStreamSource(mic).connect(node).connect(ctx.destination)
     setHint("Mic on · local only · 15 min max")
   }catch{if(!closed){end();setHint("Could not open microphone.")}}
 }
 if(!on && !available && !hint)return null
 return <div className="text-xs space-y-1">
   <button className="osLink" disabled={!on&&!available} aria-pressed={on} title="Use local speech, then say Hey Skydive followed by a task. Opens a draft only." onClick={()=>on?session.current?.():void start()}>{on?"Stop standby mic":"Hey Skydive · standby"}</button>
   {hint&&<p role="status">{hint}</p>}
   {on&&<p>Say “Hey Skydive” and a task in one phrase. Review the draft before running.</p>}
 </div>
}
