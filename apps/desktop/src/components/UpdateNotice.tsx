import {useEffect,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {api,isTauriRuntime} from "../tauriApi"
import type {UpdateInfo} from "../types"

export function UpdateNotice({enabled}:{enabled:boolean}){
 const [release,setRelease]=useState<UpdateInfo|null>(null)
 const [failed,setFailed]=useState(false)
 const [installing,setInstalling]=useState(false)
 const [error,setError]=useState("")
 async function install(){
   if(!release?.installable||installing||!window.confirm("Install OpenSkydive "+release.latest+"? Save your work first. The app will close to install the update."))return
   setInstalling(true);setError("")
   try{await invoke("install_update",{version:release.latest})}
   catch(e){setError(String(e))}
   finally{setInstalling(false)}
 }
 useEffect(()=>{
   if(!enabled||!isTauriRuntime())return
   let stopped=false
   const check=()=>void api.checkForUpdate().then(r=>{if(!stopped)setRelease(r)}).catch(()=>{})
   check()
   const timer=setInterval(check,86400000)
   return ()=>{stopped=true;clearInterval(timer)}
 },[enabled])
 if(!enabled||!release)return null
 return <div className="text-xs space-y-1">
   {release.installable&&<button className="osLink" disabled={installing} onClick={install}>{installing?"Verifying update…":"Install "+release.latest}</button>}
   {error&&<p role="alert">{error}</p>}
   <div className="flex items-center justify-between">
   <button className="underline" onClick={()=>void invoke("open_project_url",{url:release.url}).catch(()=>setFailed(true))}>{failed?"Check GitHub releases":release.installable?"Release notes":"Update to "+release.latest}</button>
   <button disabled={installing} aria-label="Dismiss update" onClick={()=>setRelease(null)}>×</button>
 </div></div>
}
