import type {AgentStatusEvent} from "./types"
import type {Reminder} from "./assistant"

export type Pending={id:string,text:string,scope:string,mode:string}
export type Memory={id:string,scope:string,question:string,reply:string}
export type Schedule={kind:"briefing"|"note",due:number,last?:string}
export type Day={
  pending:Pending[]
  remember:boolean
  recent:Memory[]
  apps:Record<string,number>
  schedules:Schedule[]
}
export const emptyDay:Day={pending:[],remember:false,recent:[],apps:{},schedules:[]}

export function completed<T extends Day>(book:T,event:AgentStatusEvent,scope:string):T {
  if(!book.remember||event.phase!=="completed"||event.mode!=="drive"||
      book.recent.some(m=>m.id===event.runId))return book
  const entry={id:event.runId,scope,question:event.task.slice(0,350),reply:event.message.slice(0,440)}
  const apps={...book.apps}
  const app=event.appExe.toLowerCase()
  if(/^[a-z0-9._ -]{1,60}\.exe$/.test(app)&&app!=="unknown.exe")apps[app]=(apps[app]??0)+1
  return {...book,recent:[entry,...book.recent].slice(0,8),
    apps:Object.fromEntries(Object.entries(apps).sort((a,b)=>b[1]-a[1]).slice(0,20))}
}

export function followup(text:string){
  if(/^make (?:it|this) (?:bigger|smaller)[.!?]*$/i.test(text.trim()))return false
  return /^(?:now[, ]+)?(?:send|share|forward|post|email|rewrite|summarize|translate|shorten|expand|make|read|copy|save) (?:it|that|this|the result|the draft)\b/i.test(text.trim())
}
export function needsRecipient(text:string){
  return /^(?:now[, ]+)?(?:send|share|forward|post|email) (?:it|that|this|the result|the draft) (?:to|with) (?:him|her|them)[.!?]*$/i.test(text.trim())
}

export function nextDay(due:number,now:number) {
  const d=new Date(due), today=new Date(now)
  today.setHours(d.getHours(),d.getMinutes(),0,0)
  if(today.getTime()<=now)today.setDate(today.getDate()+1)
  return today.getTime()
}

export function briefing(book:Day & {reminders:Reminder[]},unfinished:number,now=Date.now()){
  const today=new Date(now), end=new Date(now)
  end.setHours(24,0,0,0)
  const items=book.reminders.filter(r=>r.due<end.getTime()).sort((a,b)=>a.due-b.due)
  const next=items[0]
  const time=next&&new Date(next.due).toLocaleTimeString([],{hour:"numeric",minute:"2-digit"})
  const first=next?` ${next.due<=now?"Due now":"Next at "+time}, ${next.title}.`:""
  const count=(n:number,unit:string)=>n+" "+unit+(n===1?"":"s")
  return `It's ${today.toLocaleDateString([],{weekday:"long",month:"long",day:"numeric"})}. You have ${count(items.length,"reminder")} through today, ${count(book.pending.length,"queued task")} and ${count(unfinished,"interrupted task")}.${first}`
}
