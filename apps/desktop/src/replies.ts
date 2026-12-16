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
export function useReplies(status:AgentStatusEvent|null, busy:boolean) {
  const [enabled,enable]=useState(()=>localStorage.getItem("os.localReplies")==="yes")
  const [available,setAvailable]=useState(false)
  const last=useRef("")
  const synth=window.speechSynthesis
  useEffect(()=>{
    if(!synth)return
    const update=()=>setAvailable(!!localVoice(synth.getVoices(),navigator.language))
    update()
    synth.addEventListener("voiceschanged",update)
    return ()=>synth.removeEventListener("voiceschanged",update)
  },[synth])
  useEffect(()=>{
    if(!status||status.phase!=="completed"||status.runId===last.current)return
    last.current=status.runId
    if(!enabled||busy||!status.message.trim()||!synth)return
    const voice=localVoice(synth.getVoices(),navigator.language)
    if(!voice)return
    const line=new SpeechSynthesisUtterance(status.message.slice(0,500))
    line.voice=voice
    line.lang=voice.lang
    const cancel=()=>synth.cancel()
    const key=(e:KeyboardEvent)=>{if(e.key==="Escape")cancel()}
    window.addEventListener("keydown",key)
    synth.speak(line)
    return ()=>{window.removeEventListener("keydown",key);cancel()}
  },[status,busy,enabled,synth])
  return {enabled,available,toggle:(value:boolean)=>{
    enable(value)
    localStorage.setItem("os.localReplies",value?"yes":"no")
  }}
}
