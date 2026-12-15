import {useEffect,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {api,isTauriRuntime} from "../tauriApi"
import type {UpdateInfo} from "../types"

export function UpdateNotice({enabled}:{enabled:boolean}){
 const [release,setRelease]=useState<UpdateInfo|null>(null)
 const [failed,setFailed]=useState(false)
 useEffect(()=>{
   if(!enabled||!isTauriRuntime())return
   let stopped=false
   const check=()=>void api.checkForUpdate().then(r=>{if(!stopped)setRelease(r)}).catch(()=>{})
   check()
   const timer=setInterval(check,86400000)
   return ()=>{stopped=true;clearInterval(timer)}
 },[enabled])
 if(!enabled||!release)return null
 return <div className="flex items-center justify-between text-xs">
   <button className="underline" onClick={()=>void invoke("open_project_url",{url:release.url}).catch(()=>setFailed(true))}>{failed?"Check GitHub releases":"Update to "+release.latest}</button>
   <button aria-label="Dismiss update" onClick={()=>setRelease(null)}>×</button>
 </div>
}
