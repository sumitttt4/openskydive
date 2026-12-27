import {useState,useRef} from "react"
import {parseReminder,type Assistant} from "../assistant"
import {invoke} from "@tauri-apps/api/core"

type Job={id:string,task:string,model:string,steps?:string[],error?:string,}
const card="card"
const field="field"
export function ReminderBar({a}:{a:Assistant}){
 const r=a.due
 if(!r)return null
 return <section role="alert" className={card}>
   <strong>Reminder · {r.title}</strong>
   <div className="flex gap-4"><button className="osAction" onClick={()=>a.dismiss(r)}>Done</button>
   <button onClick={()=>a.replace(r.id,{...r,due:Date.now()+300000})}>Snooze 5 min</button></div>
 </section>
}
export function AssistantPanel({a,model,scope,draft,load,children}:{children?:React.ReactNode,a:Assistant,model:string,scope:string,draft:string,load:(s:string)=>void}){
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
 const planner=/^(opencode|claude-cli|codex|acp):/.test(model)
 return <div className="max-w-4xl mx-auto space-y-4 assistantPage">
 <header className="pageHead"><h1>Assistant</h1>
 <p>Manage your day, saved tasks and local memory. Encrypted on this Windows account.</p></header>
 {children}
 <section className="setGroup">
 <label className="setRow"><div><strong>Pause memory and activity</strong><p>For this session only. Reminders stay on. Run History is kept separately.</p></div>
 <input type="checkbox" className="setSwitch" aria-label="Pause memory and activity for this session" checked={a.paused} onChange={e=>a.pause(e.target.checked)}/></label>
 </section>
 <fieldset disabled={!a.ready} className="space-y-4">
 <section className={card}><h2>Reminders</h2>
 <p className="cardHelp">Shown here when they are due, while OpenSkydive is running. No AI is used.</p>
 <input className={field} aria-label="Reminder text" placeholder="Remind me in 10 minutes to stretch" maxLength={160} value={title} onChange={e=>name(e.target.value)}/>
 <div className="cardActions">
 <input className={field+" w-auto"} aria-label="Optional local time" type="datetime-local" value={when} onChange={e=>time(e.target.value)}/>
 <label className="inlineCheck"><input type="checkbox" checked={daily} onChange={e=>repeat(e.target.checked)}/> Daily</label>
 <button className="osAction" onClick={schedule}>Set reminder</button>
 {draft.trim()&&<button className="textBtn" onClick={()=>name(draft)}>Use spoken draft</button>}</div>
 {message&&<p role="status" className="cardHelp">{message}</p>}
 {book.reminders.length>0&&<ul className="itemList">{book.reminders.map(r=><li key={r.id}><span>{r.title} · {new Date(r.due).toLocaleString()}{r.daily?" · daily":""}</span><button className="textBtn" onClick={()=>a.replace(r.id)}>Remove</button></li>)}</ul>}
 </section>
 {!a.paused&&<section className={card}><h2>Preferences <span className="cardMeta">{model.startsWith("demo:")?"Offline demo":model}</span></h2>
 <p className="cardHelp">Saved for this model. Sent only when you add them to a task.</p>
 <textarea className={field} rows={3} placeholder="I prefer short replies" maxLength={450} value={note} onChange={e=>{const value=e.target.value;set(b=>({...b,notes:{...b.notes,[scope]:value}}))}}/>
 <div className="cardActions"><button className="osAction" disabled={!note.trim()} onClick={()=>load("Writing preferences only: "+JSON.stringify(note)+"\n"+draft)}>Add to draft</button>
 <button className="textBtn" onClick={()=>set(b=>({...b,notes:Object.fromEntries(Object.entries(b.notes).filter(([k])=>k!==scope))}))}>Forget this model</button>
 <button className="textBtn" onClick={()=>{if(confirm("Delete all assistant preferences?"))set(b=>({...b,notes:{}}))}}>Forget all</button></div></section>}
 {(planner||jobs.length>0)&&<section className={card}><h2>Parallel plans</h2>
 <p className="cardHelp">Ask for up to three plans at once. Each runs in its own session and nothing is done until you review it.</p>
 <input aria-label="Planning goal" className={field} maxLength={900} value={task} placeholder="Plan a task for one window" onChange={e=>edit(e.target.value)}/>
 <div className="cardActions"><button className="osAction" disabled={!task.trim()||inFlight>=3||!planner} onClick={plan}>Plan with {model}</button></div>
 {jobs.map(j=><article key={j.id} className="planJob"><strong>{j.task}</strong> <span className="cardMeta">{j.model}</span>
 <p className="cardHelp">{j.error??(j.steps?"Ready":"Planning…")}</p>
 {j.steps?.map((s,i)=><p key={i}>{i+1}. {s}</p>)}
 <div className="cardActions">{j.steps&&<button className="osLink" onClick={()=>load(j.task+"\n"+j.steps!.join("\n"))}>Review in Mission Control</button>}
 {j.steps||j.error?<button className="textBtn" onClick={()=>update(all=>all.filter(x=>x.id!==j.id))}>Remove</button>:<button className="textBtn" onClick={()=>void invoke("cancel_plan",{id:j.id}).catch(()=>notify("Could not cancel plan"))}>Stop plan</button>}</div></article>)}
 </section>}
 <section className={card}><h2>Activity and usage</h2>
 <label className="setRow"><div><strong>Keep an activity log</strong><p>The last 500 events. Never prompts, typed text or screenshots.</p></div>
 <input type="checkbox" className="setSwitch" aria-label="Keep the last 500 events without prompts, typed text or screenshots" checked={book.record} onChange={e=>{const record=e.target.checked;set(b=>({...b,record}))}}/></label>
 <div className="statRow"><span><b>{finished.length}</b>finished runs</span><span><b>{(ms/60000).toFixed(1)}</b>minutes</span><span><b>{finished.reduce((n,e)=>n+(e.turn??0),0)}</b>turns</span></div>
 <label className="setRow"><div><strong>Cost estimate</strong><p>{rate&&+rate>=0?`About $${(ms/60000*Number(rate)).toFixed(2)} so far, before token charges and Live audio.`:"Optional. Enter what one minute of running costs you."}</p></div>
 <input type="number" min="0" aria-label="Optional estimate ($ per run minute)" placeholder="$ / min" value={rate} className={field+" w-28"} onChange={e=>price(e.target.value)}/></label>
 {book.log.length>0&&<><div className="cardActions"><input className={field} value={query} placeholder="Filter by action, status or run ID" onChange={e=>search(e.target.value)}/>
 <button className="osLink" onClick={()=>{if(confirm("Clear assistant activity?"))set(b=>({...b,log:[]}))}}>Clear</button></div>
 <div className="logList">{book.log.filter(e=>(e.event+" "+e.run).includes(query.toLowerCase())).map((e,i)=><p key={i}>{new Date(e.time).toLocaleString()} · {e.run.slice(0,8)} · {e.event} · {e.ms} ms</p>)}</div></>}
 </section></fieldset></div>
}
