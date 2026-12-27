import {emptyDay,type Day} from "./day"
import {invoke} from "@tauri-apps/api/core"
import {useEffect,useRef,useState} from "react"
import {isTauriRuntime,listenEvent} from "./tauriApi"
import type {AgentStepEvent,AgentStatusEvent} from "./types"

export type Reminder={id:string,title:string,due:number,daily:boolean}
export type Entry={time:number,run:string,step:number,event:string,ms:number,mode?:string,turn?:number}
export type Book=Day & {notes:Record<string,string>, reminders:Reminder[], log:Entry[], record:boolean}
const empty:Book={...emptyDay,notes:{},reminders:[],log:[],record:false}
export function parseReminder(text:string,now:number):Reminder|null{
 const words=["zero","one","two","three","four","five","six","seven","eight","nine","ten"]
 const normalized=text.trim().replace(/^remind me in ([a-z]+) /i,(m,word:string)=>{
   const n=words.indexOf(word.toLowerCase())
   return n>0?"remind me in "+n+" ":m
 })
 const match=/^remind me in (\d{1,4}) (seconds?|minutes?|hours?) to (.{1,150})$/i.exec(normalized)
 if(!match)return null
 const delay=Number(match[1])*({s:1000,m:60000,h:3600000}[match[2][0].toLowerCase()]??0)
 if(!delay||delay>604800000)return null
 return {id:crypto.randomUUID(),title:match[3],due:now+delay,daily:false}
}
export function stepEntry(ev:AgentStepEvent):Entry {
 // Keep only a fixed action vocabulary. Labels and raw steps may contain private input.
 const action=/^(click|scroll|move|type|press|drag|wait|focus|done|double_click)\b/i.exec(ev.raw.trim())?.[1]?.toLowerCase()??"step"
 return {time:Date.now(),run:ev.runId,step:ev.stepIndex,event:action+" · "+ev.status,ms:ev.dispatchMs}
}
export function useBook(){
 const [book,set]=useState<Book>(empty)
 const [ready,enable]=useState(false)
 const [problem,warn]=useState("")
 const [paused,pause]=useState(false)
 const [now,tick]=useState(Date.now)
 const queue=useRef(Promise.resolve())
 useEffect(()=>{
   let alive=true
   if(!isTauriRuntime()){enable(true);return}
   invoke<string>("assistant_store",{data:null}).then(raw=>{
     if(!alive)return
     if(raw)set({...empty,...JSON.parse(raw)})
     enable(true)
   }).catch(()=>{if(alive)warn("Encrypted data unavailable. Check Windows Credential Manager and restart.")})
   return ()=>{alive=false}
 },[])
 useEffect(()=>{
   if(!ready||!isTauriRuntime()||book===empty)return
   queue.current=queue.current.then(()=>invoke<void>("assistant_store",{data:JSON.stringify(book)}))
     .then(()=>warn("")).catch(()=>warn("Changes could not be saved. Check Windows Credential Manager."))
 },[book,ready])
 useEffect(()=>{
   const next=Math.min(...book.reminders.map(r=>r.due))
   if(!Number.isFinite(next)||next<=now)return
   const timer=setTimeout(()=>tick(Date.now()),Math.min(60000,Math.max(0,next-Date.now())))
   return ()=>clearTimeout(timer)
 },[book.reminders,now])
 useEffect(()=>{
   if(!ready||paused||!book.record)return
   let alive=true
   const add=(e:Entry)=>{if(alive)set(b=>({...b,log:[e,...b.log].slice(0,500)}))}
   const subs=[
     listenEvent<AgentStepEvent>("agent://step",ev=>add(stepEntry(ev))),
     listenEvent<AgentStatusEvent>("agent://status",ev=>{
       if(["completed","error","killed","paused","awaiting_confirm"].includes(ev.phase))
         add({time:Date.now(),run:ev.runId,step:0,event:ev.phase,ms:ev.elapsedMs,mode:ev.mode,turn:ev.turn})
     })]
   return ()=>{alive=false;for(const sub of subs)void sub.then(off=>off()).catch(()=>{})}
 },[ready,book.record,paused])
 const due=book.reminders.find(r=>r.due<=now)
 useEffect(()=>{
   if(!due||!window.AudioContext)return
   const audio=new AudioContext()
   const tone=audio.createOscillator(), volume=audio.createGain()
   tone.frequency.value=740
   volume.gain.value=0.06
   tone.connect(volume).connect(audio.destination)
   tone.start()
   tone.stop(audio.currentTime+0.25)
   tone.onended=()=>{void audio.close()}
   return ()=>{if(audio.state!=="closed")void audio.close()}
 },[due?.id,due?.due])
 function replace(id:string,next?:Reminder){
   set(b=>({...b,reminders:[...b.reminders.filter(r=>r.id!==id),...(next?[next]:[])]}))
 }
 function dismiss(r:Reminder){
   const d=new Date(r.due)
   if(r.daily)do{d.setDate(d.getDate()+1)}while(d.getTime()<=Date.now())
   replace(r.id,r.daily?{...r,due:d.getTime()}:undefined)
 }
 return {book,set,ready,problem,paused,pause,due,replace,dismiss}
}
export type Assistant=ReturnType<typeof useBook>
