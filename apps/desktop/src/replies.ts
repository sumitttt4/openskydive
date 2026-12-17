import {useEffect, useRef, useState} from "react"
import type {AgentStatusEvent} from "./types"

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
  const [available,setAvailable]=useState(false)
  const [error,setError]=useState("")
  const last=useRef("")
  const synth=window.speechSynthesis
  const id=status?.runId
  const completed=status?.phase==="completed"
  const message=status?.message.trim()??""
  useEffect(()=>{
    if(!synth)return
    const update=()=>setAvailable(!!localVoice(synth.getVoices(),navigator.language))
    update()
    synth.addEventListener("voiceschanged",update)
    const key=(e:KeyboardEvent)=>{if(e.key==="Escape")synth.cancel()}
    window.addEventListener("keydown",key)
    return ()=>{synth.removeEventListener("voiceschanged",update);window.removeEventListener("keydown",key);synth.cancel()}
  },[synth])
  function play(){
    if(!synth||busy||!completed||!message)return
    const voice=localVoice(synth.getVoices(),navigator.language)
    if(!voice)return
    synth.cancel()
    setError("")
    const line=new SpeechSynthesisUtterance(message.slice(0,500))
    line.voice=voice
    line.lang=voice.lang
    line.onerror=e=>{
      if(e.error!=="canceled"&&e.error!=="interrupted")setError("Couldn’t play this reply. Check your Windows voice and audio output.")
    }
    synth.speak(line)
  }
  useEffect(()=>{
    setError("")
    synth?.cancel()
  },[id,busy,synth])
  useEffect(()=>{
    if(!id||!completed||last.current===id)return
    if(enabled&&(!available||busy))return
    last.current=id
    if(enabled)play()
  },[id,completed,enabled,available,busy,message])
  return {enabled,available,play,error,busy,toggle:(value:boolean)=>{
    if(!value)synth?.cancel()
    setPreference(value?"yes":"no")
    localStorage.setItem("os.localReplies",value?"yes":"no")
  }}
}
