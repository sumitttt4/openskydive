import {useEffect,useState} from "react"
import {listenEvent} from "../tauriApi"
import {api} from "../tauriApi"
import type {AgentStatusEvent} from "../types"
import "./buddy.css"

export const skins=["Chute","Sprout","Orbit","Mochi","Fin","Pixel"]
export const palette=["#ff7438","#80d897","#609dff","#ff98af","#49cddc","#f9cb52"]
export type Mood="idle"|"listening"|"thinking"|"working"|"speaking"|"done"|"error"|"sleep"
export type Look={skin:number,color:string,size:number,photo:string}
export type Signal={mood:Mood,label:string,level?:number}
export const initialLook:Look={skin:0,color:palette[0],size:40,photo:""}

export function Buddy({look,mood="idle",level=0}:{look:Look,mood?:Mood,level?:number}){
 const {color,size,skin,photo}=look
 if(skin===-1)return null
 const asleep=mood==="sleep",happy=mood==="done"
 return <div className={"buddy buddy-"+mood} style={{width:size,height:size}} aria-hidden="true">
  <div style={{transform:"scale("+(1+Math.min(1,level)*.1)+")"}}>
  {skin===6&&photo?<img src={photo} alt=""/>:
  <svg viewBox="0 0 64 64" fill={color} stroke="#201e24" strokeWidth="2.4" strokeLinejoin="round" strokeLinecap="round">
    {skin===0&&<><path d="M6 25 20 47M58 25 44 47M22 25l4 17M42 25l-4 17" fill="none"/>
      <path d="M4 27C7-4 57-4 60 27Q51 21 42 27Q32 21 22 27Q13 21 4 27Z"/>
      <path d="M22 26Q23 5 32 5Q41 5 42 26Q32 21 22 26" fill="#fff5dd"/>
      <rect x="15" y="31" width="34" height="27" rx="13"/></>}
    {skin===1&&<><path d="M32 25Q9 25 10 6Q31 6 32 25Q33 4 54 4Q54 23 32 25Z"/><path d="M7 45Q7 20 32 20Q57 20 57 45Q57 59 32 59Q7 59 7 45Z"/></>}
    {skin===2&&<><circle cx="32" cy="33" r="24"/><path d="M9 30C-8 46 13 54 44 44Q70 35 55 26" fill="none" stroke="#fff1b2" strokeWidth="5"/><path d="m51 3 2 5 5 2-5 2-2 5-2-5-5-2 5-2Z" fill="#fff1b2" strokeWidth="1.4"/></>}
    {skin===3&&<path d="M10 31Q-2 -5 19 12L27 20Q32 19 37 20L45 12Q66-5 54 31Q68 59 32 59Q-4 59 10 31Z"/>}
    {skin===4&&<><path d="M13 27 2 19Q-1 35 12 39Q27 70 59 38Q56 12 36 17L25 6 24 20Z"/><path d="M22 47Q16 60 35 52Z"/></>}
    {skin===5&&<><path d="M32 19V8"/><circle cx="32" cy="7" r="4"/><rect x="4" y="16" width="56" height="40" rx="10"/><rect x="11" y="23" width="42" height="26" rx="7" fill="#fff6db"/></>}
    <g transform={"translate("+(skin===4?5:0)+" "+[43,38,30,37,32,33][skin]+")"} fill="none" strokeWidth="3">
     <g className="buddy-eyes">{[25,39].map(x=><path key={x} transform={"translate("+x+" 0)"} d={asleep?"M-2 0h4":happy?"M-3 1Q0-4 3 1":"M0-2v4"}/>)}</g>
     <path d={mood==="error"?"M29 8q3-4 6 0":"M29 6q3 4 6 0"} strokeWidth="2"/>
     {mood==="speaking"&&<ellipse className="buddy-mouth" cx="32" cy="7" rx="3" ry="3" fill="#201e24"/>}
    </g>
  </svg>}
  </div>
 </div>
}

export async function portrait(file:File){
 if(!["image/png","image/jpeg","image/webp"].includes(file.type)||file.size>8*1024*1024)throw Error("Choose a PNG, JPEG or WebP under 8 MB.")
 const image=await createImageBitmap(file)
 try{
   const canvas=document.createElement("canvas")
   canvas.width=canvas.height=192
   const side=Math.min(image.width,image.height)
   const ctx=canvas.getContext("2d")
   if(!ctx)throw Error("Image processing unavailable")
   ctx.drawImage(image,(image.width-side)/2,(image.height-side)/2,side,side,0,0,192,192)
   return canvas.toDataURL("image/webp",.86)
 }finally{image.close()}
}

export function useBuddy(){
 const [look,setLook]=useState<Look|null>(null)
 const [state,setState]=useState<Signal>({mood:"idle",label:"Live"})
 useEffect(()=>{
   let disposed=false
   const handlers=[
     listenEvent<Look>("live://look",v=>{setLook(v);setState({mood:"idle",label:"Live"})}),
     listenEvent<string>("live://closed",()=>setLook(null)),
     listenEvent<Signal>("live://mood",setState),
     listenEvent<AgentStatusEvent>("agent://status",s=>{
       const labels:Partial<Record<AgentStatusEvent["phase"],Signal>>={
         planning:{mood:"thinking",label:"Thinking"},capturing:{mood:"thinking",label:"Looking"},
         acting:{mood:"working",label:"Working"},awaiting_confirm:{mood:"idle",label:"Check approval"},
         paused:{mood:"sleep",label:"Paused"},completed:{mood:"done",label:"Done"},
         error:{mood:"error",label:"Check history"},killed:{mood:"idle",label:"Stopped"}}
       const v=labels[s.phase];if(v)setState(v)
     })
   ]
   const off: (()=>void)[]=[]
   handlers.forEach(h=>void h.then(fn=>disposed?fn():off.push(fn)))
   return ()=>{disposed=true;off.forEach(fn=>fn())}
 },[])
 if(!look)return null
 return <div className="buddy-pill" role="status"><Buddy look={look} {...state}/><span>{state.label}</span>
   <button onClick={()=>void api.agentStopRun()} aria-label="End Live">Stop</button></div>
}
