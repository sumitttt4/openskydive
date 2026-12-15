import {useState} from "react"
import {Buddy,initialLook,skins,palette,portrait,type Look} from "./Buddy"

export function restore():Look{
 try{
   const v=JSON.parse(localStorage.getItem("live-look")||"null")
   if(v&&Number.isInteger(v.skin)&&v.skin>=-1&&v.skin<=6&&/^#[0-9a-f]{6}$/i.test(v.color)&&v.size>=28&&v.size<=44&&typeof v.photo==="string"&&(!v.photo||/^data:image\/(webp|png);base64,/.test(v.photo)))return v
 }catch{}
 return initialLook
}

export function LiveOptions({look,change}:{look:Look,change:(l:Look)=>void}){
 const [error,setError]=useState("")
 const choose=(skin:number)=>change({...look,skin,color:palette[skin]??look.color})
 return <details className="space-y-3">
  <summary className="cursor-pointer">Companion · {skins[look.skin]??(look.skin===6?"My photo":"Hidden")}</summary>
  <div className="buddy-grid">
    {skins.map((name,i)=><button key={name} type="button" aria-pressed={look.skin===i} onClick={()=>choose(i)}>
      <Buddy look={{...look,skin:i,size:42,color:i===look.skin?look.color:palette[i]}} mood={i===look.skin?"listening":"idle"}/>{name}</button>)}
    {look.photo&&<button type="button" aria-pressed={look.skin===6} onClick={()=>choose(6)}><Buddy look={{...look,skin:6}}/>My photo</button>}
    <button type="button" onClick={()=>choose((Math.max(0,look.skin)+1+Math.floor(Math.random()*5))%6)}>Shuffle</button>
    <button type="button" aria-pressed={look.skin===-1} onClick={()=>choose(-1)}>Hide</button>
  </div>
  <div className="flex gap-3 flex-wrap items-center">
    <input type="color" aria-label="Character color" value={look.color} onChange={e=>change({...look,color:e.target.value})}/>
    <label>Size <input type="range" min={28} max={44} value={look.size} onChange={e=>change({...look,size:Number(e.target.value)})}/></label>
    <label className="cursor-pointer underline">Use one photo<input className="sr-only" type="file" accept="image/png,image/jpeg,image/webp" onChange={async e=>{
      const file=e.currentTarget.files?.[0];e.currentTarget.value=""
      if(!file)return
      try{change({...look,skin:6,photo:await portrait(file)});setError("")}catch(err){setError(String(err))}
    }}/></label>
    {look.photo&&<button type="button" onClick={()=>change({...look,photo:"",skin:0})}>Remove photo</button>}
  </div>
  <p className="text-muted">Photos are cropped to a circle and animated on this device. Share your colors and character as a skin without including your photo.</p>
  <div className="flex items-center gap-3">
    <button type="button" onClick={()=>{
      const {skin,color,size}=look
      const url=URL.createObjectURL(new Blob([JSON.stringify({skin:skins[skin]?skin:0,color,size})],{type:"application/json"}))
      const link=document.createElement("a");link.href=url;link.download="skydive-skin.json";link.click();setTimeout(()=>URL.revokeObjectURL(url),1000)
    }}>Export skin</button>
    <label className="cursor-pointer">Import skin<input type="file" className="sr-only" accept=".json" onChange={async e=>{
      const file=e.target.files?.[0];e.target.value=""
      if(!file)return
      try{
        if(file.size>2048)throw Error()
        const {skin,color,size}=JSON.parse(await file.text())
        if(!Number.isInteger(skin)||!skins[skin]||typeof color!=="string"||!/^#[0-9a-f]{6}$/i.test(color)||!Number.isInteger(size)||size<28||size>44)throw Error()
        change({...look,skin,color,size});setError("")
      }catch{setError("Choose a valid OpenSkydive skin.")}
    }}/></label>
  </div>
  {error&&<p role="alert">{error}</p>}
 </details>
}
