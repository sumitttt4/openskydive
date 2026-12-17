import {useState,useRef} from "react"
import {parseReminder,type Assistant} from "../assistant"
import {invoke} from "@tauri-apps/api/core"

type Job={id:string,task:string,model:string,steps?:string[],error?:string,}
const card="rounded-2xl border border-line bg-surface p-5 space-y-3"
const field="rounded-lg border border-line bg-canvas p-2 w-full"
export function ReminderBar({a}:{a:Assistant}){
 const r=a.due
 if(!r)return null
 return <section role="alert" className={card}>
   <strong>Reminder · {r.title}</strong>
   <div className="flex gap-4"><button className="osAction" onClick={()=>a.dismiss(r)}>Done</button>
   <button onClick={()=>a.replace(r.id,{...r,due:Date.now()+300000})}>Snooze 5 min</button></div>
 </section>
}
export function AssistantPanel({a,model,scope,draft,load}:{a:Assistant,model:string,scope:string,draft:string,load:(s:string)=>void}){
 const {book,set}=a
 const [query,search]=useState("")
 const [title,name]=useState("")
 const [when,time]=useState("")
 const [daily,repeat]=useState(false)
 const [task,edit]=useState("")
 const [jobs,update]=useState<Job[]>([])
 const running=useRef(0)
 const [inFlight,count]=useState(0)
 const note=book.notes[scope]??""
 const finished=book.log.filter(e=>["completed","error","killed"].includes(e.event))
 const [rate,price]=useState("")
 const ms=finished.reduce((n,e)=>n+e.ms,0)
 const [message,notify]=useState("")
 async function plan(){
   if(!task.trim()||running.current>=3||! /^(opencode|claude-cli|codex|acp):/.test(model))return
   const job={id:crypto.randomUUID(),task,model}
   running.current++;count(running.current)
   update(j=>[job,...j]);edit("")
   const finish=(result:Partial<Job>)=>update(j=>j.map(v=>v.id===job.id?{...v,...result}:v))
   try{finish({steps:await invoke<string[]>("parallel_plan",{id:job.id,model:model.replace(/^opencode:/,""),goal:task})})}
   catch(e){finish({error:String(e)==="Stopped"?"Stopped":"Planning failed. Check the CLI connection."})}
   finally{running.current--;count(running.current)}
 }
 function schedule(){
   const relative=parseReminder(title,Date.now())
   const due=when?new Date(when).getTime():relative?.due
   if(!title.trim()||!due||due<=Date.now()||book.reminders.length>=50){notify("Choose a future time and a title. Up to 50 reminders.");return}
   const id=crypto.randomUUID()
   a.replace(id,{id,title:when?title:relative!.title,due,daily})
   name("");time("");repeat(false);notify("Reminder scheduled.")
 }
 return <div className="max-w-4xl mx-auto space-y-4 text-[13px]">
 <h1 className="font-display text-[26px]">Assistant</h1>
 <p>Encrypted on this Windows account. Background plans stay in this session.</p>
 <label><input type="checkbox" checked={a.paused} onChange={e=>a.pause(e.target.checked)}/> Pause memory and activity for this session</label>
 <p className="text-muted">Run History and provider retention are separate. Reminders stay active.</p>
 <fieldset disabled={!a.ready} className="space-y-4">
 <section className={card}><h2 className="text-lg">Reminders</h2>
 <p>Keep the dashboard running. Due reminders appear here on return. No AI call.</p>
 <input className={field} aria-label="Reminder text" placeholder="Remind me in 10 minutes to stretch" maxLength={160} value={title} onChange={e=>name(e.target.value)}/>
 <div className="flex gap-3 items-center flex-wrap">
 <input className="border border-line rounded-lg p-2 bg-canvas" aria-label="Optional local time" type="datetime-local" value={when} onChange={e=>time(e.target.value)}/>
 <label><input type="checkbox" checked={daily} onChange={e=>repeat(e.target.checked)}/> Daily</label>
 <button className="osAction" onClick={schedule}>Set reminder</button>
 <button onClick={()=>name(draft)}>Use spoken draft</button></div>
 <p role="status">{message}</p>
 {book.reminders.map(r=><div className="flex justify-between" key={r.id}>{r.title} · {new Date(r.due).toLocaleString()} {r.daily?" · daily":""}<button onClick={()=>a.replace(r.id)}>Remove</button></div>)}
 </section>
 {!a.paused&&<section className={card}><h2 className="text-lg">Preferences · {model.startsWith("demo:")?"Offline demo":model}</h2>
 <p>Saved automatically for this model and endpoint. Only shared when you add them to a draft and run it. They can then appear in Run History.</p>
 <textarea className={field} placeholder="I prefer short replies" maxLength={450} value={note} onChange={e=>{const value=e.target.value;set(b=>({...b,notes:{...b.notes,[scope]:value}}))}}/>
 <div className="flex gap-4"><button className="osAction" disabled={!note.trim()} onClick={()=>load("Writing preferences only: "+JSON.stringify(note)+"\n"+draft)}>Add to draft</button>
 <button onClick={()=>set(b=>({...b,notes:Object.fromEntries(Object.entries(b.notes).filter(([k])=>k!==scope))}))}>Forget this model</button>
 <button onClick={()=>{if(confirm("Delete all assistant preferences?"))set(b=>({...b,notes:{}}))}}>Forget all</button></div></section>}
 <section className={card}><h2 className="text-lg">Parallel plans</h2>
 <p>Send up to three independent planning requests to Codex, ACP, OpenCode or Claude Code. Each gets its own session and the entered goal. Your provider’s usage limits apply. Review each response before using it. Only one foreground task runs at a time.</p>
 <input aria-label="Planning goal" className={field} maxLength={900} value={task} placeholder="Plan a task for one window" onChange={e=>edit(e.target.value)}/>
 <button className="osAction" disabled={!task.trim()||inFlight>=3||! /^(opencode|claude-cli|codex|acp):/.test(model)} onClick={plan}>Plan with {model}</button>
 {jobs.map(j=><article key={j.id} className="border-t border-line pt-3"><strong>{j.task}</strong> · {j.model} · {j.id.slice(0,8)}
 <p>{j.error??(j.steps?"Ready":"Planning…")}</p>
 {j.steps?.map((s,i)=><p key={i}>{i+1}. {s}</p>)}
 <div className="flex gap-4">{j.steps&&<button className="osLink" onClick={()=>load(j.task+"\n"+j.steps!.join("\n"))}>Review in Mission Control</button>}
 {j.steps||j.error?<button onClick={()=>update(all=>all.filter(x=>x.id!==j.id))}>Remove</button>:<button onClick={()=>void invoke("cancel_plan",{id:j.id}).catch(()=>notify("Could not cancel plan"))}>Stop plan</button>}</div></article>)}
 </section>
 <section className={card}><h2 className="text-lg">Activity and usage</h2>
 <label><input type="checkbox" checked={book.record} onChange={e=>{const record=e.target.checked;set(b=>({...b,record}))}}/> Keep the last 500 events without prompts, typed text or screenshots</label>
 <p>{finished.length} finished runs · {(ms/60000).toFixed(2)} minutes · {finished.reduce((n,e)=>n+(e.turn??0),0)} turns</p>
 <label>Optional estimate ($ per run minute) <input type="number" min="0" value={rate} className="bg-canvas border border-line p-2" onChange={e=>price(e.target.value)}/></label>
 {rate&&+rate>=0&&<p>Estimated runtime cost ${(ms/60000*Number(rate)).toFixed(2)} · excludes token charges and Live audio</p>}
 <input className={field} value={query} placeholder="Filter by action, status or run ID" onChange={e=>search(e.target.value)}/>
 <button className="osLink" onClick={()=>{if(confirm("Clear assistant activity?"))set(b=>({...b,log:[]}))}}>Clear activity</button>
 {book.log.filter(e=>(e.event+" "+e.run).includes(query.toLowerCase())).map((e,i)=><p key={i} className="font-mono text-xs">{new Date(e.time).toLocaleString()} · {e.run.slice(0,8)} · {e.event} · {e.ms} ms</p>)}
 </section></fieldset></div>
}
