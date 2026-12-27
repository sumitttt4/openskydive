import {invoke} from "@tauri-apps/api/core"
import {isTauriRuntime} from "./tauriApi"
import {useEffect, useRef, useState} from "react"
import type {AgentStatusEvent} from "./types"

/** The natural voice chosen on the Voice page, or null for the Windows voice. */
export function replyVoice(): string|null {
  const id=localStorage.getItem("os.replyVoice")
  return id&&id.startsWith("voice-")?id:null
}

export function localVoice(voices: SpeechSynthesisVoice[], language: string) {
  const locale=language.toLowerCase()
  const local=voices.filter(v=>v.localService)
  return local.find(v=>v.lang.toLowerCase()===locale)
    ?? local.find(v=>v.lang.toLowerCase().split("-")[0]===locale.split("-")[0])
    ?? local.find(v=>v.default) ?? local[0]
}

// Read only a fresh, completed reply. Never play a stale result when enabling voice.
export function useReplies(status:AgentStatusEvent|null, busy:boolean, voiceTask=false) {
  const [preference,setPreference]=useState(()=>localStorage.getItem("os.localReplies"))
  const enabled=preference===null?voiceTask:preference==="yes"
  const native=isTauriRuntime()
  const [available,setAvailable]=useState(native)
  const nativeActive=useRef(false)
  // While a reply is read out, the microphone would hear it as the next command.
  const [talking,setTalking]=useState(false)
  const quiet=useRef<ReturnType<typeof setTimeout>>(undefined)
  function talk(text:string){
    clearTimeout(quiet.current)
    setTalking(true)
    // Windows does not say when speech ends, so go by its length.
    quiet.current=setTimeout(()=>setTalking(false),900+Math.min(500,text.length)*70)
  }
  function stop(){
    clearTimeout(quiet.current)
    setTalking(false)
    synth?.cancel()
    if(nativeActive.current){
      nativeActive.current=false
      void invoke("speak_local_reply",{text:""}).catch(()=>{})
    }
  }
  const [error,setError]=useState("")
  const last=useRef("")
  const synth=window.speechSynthesis
  const id=status?.runId
  const completed=status?.phase==="completed"
  const message=status?.message.trim()??""
  useEffect(()=>{
    const update=()=>setAvailable(native||!!(synth&&localVoice(synth.getVoices(),navigator.language)))
    update()
    synth?.addEventListener("voiceschanged",update)
    const key=(e:KeyboardEvent)=>{if(e.key==="Escape")stop()}
    window.addEventListener("keydown",key)
    return ()=>{synth?.removeEventListener("voiceschanged",update);window.removeEventListener("keydown",key);stop()}
  },[synth])
  function play(){if(completed)read(message)}
  function read(message:string){
    if(busy||!message)return
    const natural=native?replyVoice():null
    const voice=!natural&&synth&&localVoice(synth.getVoices(),navigator.language)
    stop()
    setError("")
    if(!voice){
      if(native){
        nativeActive.current=true
        talk(message)
        void invoke("speak_local_reply",{text:message.slice(0,500),voice:natural}).catch(()=>{
          setTalking(false)
          if(nativeActive.current)setError("Couldn’t play this reply. Check Windows speech voices and audio output.")
        })
      }
      return
    }
    const line=new SpeechSynthesisUtterance(message.slice(0,500))
    line.voice=voice
    line.lang=voice.lang
    line.onerror=e=>{
      setTalking(false)
      if(e.error!=="canceled"&&e.error!=="interrupted")setError("Couldn’t play this reply. Check your Windows voice and audio output.")
    }
    line.onend=()=>setTalking(false)
    talk(message)
    synth.speak(line)
  }
  useEffect(()=>{
    setError("")
    stop()
  },[id,busy,synth])
  useEffect(()=>{
    if(!id||!completed||last.current===id)return
    if(enabled&&(!available||busy))return
    last.current=id
    if(enabled)play()
  },[id,completed,enabled,available,busy,message])
  return {enabled,available,talking,play,read,stop,error,busy,toggle:(value:boolean)=>{
    if(!value)stop()
    setPreference(value?"yes":"no")
    localStorage.setItem("os.localReplies",value?"yes":"no")
  }}
}
