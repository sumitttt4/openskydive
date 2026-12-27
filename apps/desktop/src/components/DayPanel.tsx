import {useEffect,useRef,useState} from "react"
import {invoke} from "@tauri-apps/api/core"
import {briefing,nextDay,type Schedule} from "../day"
import type {Assistant} from "../assistant"
import {isTauriRuntime} from "../tauriApi"
import {AudioLines,History,LayoutDashboard,Sun,MessageCircle} from "./icons"
import "./day.css"

type Props={
  a:Assistant
  scope:string
  draft:string
  load:(text:string)=>void
  enqueue:(text:string)=>boolean
  unfinished:number
  busy:boolean
  read:(text:string)=>void
  drive:boolean
  next:()=>void
}

// Remains mounted while the dashboard is hidden. A missed day never runs a
// backlog. Each local action has a fixed implementation, independent of prompts.
export function DayPanel({a,scope,draft,load,enqueue,unfinished,busy,read,drive,next}:Props){
  const {book,set}=a
  const [kind,choose]=useState<Schedule["kind"]>("briefing")
  const [time,changeTime]=useState("08:00")
  const [text,edit]=useState("")
  const [notice,notify]=useState("")
  const [now,tick]=useState(Date.now)
  const claimed=useRef(new Map<string,number>())
  const summary=briefing(book,unfinished,now)
  const recent=book.recent.filter(m=>m.scope===scope)
  const locked=!a.ready||!!a.problem
  useEffect(()=>{
    const timer=setInterval(()=>tick(Date.now()),15000)
    return ()=>clearInterval(timer)
  },[])
  useEffect(()=>{
    if(locked||busy||!isTauriRuntime())return
    const job=book.schedules.find(s=>s.due<=now)
    if(!job)return
    if(claimed.current.get(job.kind)===job.due)return
    claimed.current.set(job.kind,job.due)
    const due=nextDay(job.due,now)
    function report(last:string){
      set(b=>({...b,schedules:b.schedules.map(s=>s.kind===job!.kind&&s.due===job!.due?{...s,due,last}:s)}))
    }
    if(now-job.due>30*60000){report("Skipped after 30 minutes offline or busy.");return}
    if(job.kind==="briefing"){
      read(summary)
      report("Briefing requested at "+new Date(now).toLocaleTimeString())
    }else if(job.kind==="note"){
      void invoke<string>("daily_note").then(report).catch(e=>report(String(e)))
    }
  },[book.schedules,now,busy,locked,read,set,summary])
  function schedule(){
    if(!time)return
    const [hh,mm]=time.split(":").map(Number)
    const date=new Date()
    date.setHours(hh,mm,0,0)
    const due=nextDay(date.getTime(),Date.now())
    set(b=>({...b,schedules:[...b.schedules.filter(s=>s.kind!==kind),{kind,due}]}))
  }
  return <fieldset className="dayPanel" disabled={locked}>
    <section className="card dayBrief">
      <div><h2><Sun size={18}/>Daily briefing</h2>
        <p>{summary}</p></div>
      <button className="osLink" disabled={busy} onClick={()=>read(summary)}><AudioLines/>Read aloud</button>
    </section>
    <section className="card">
      <h2><LayoutDashboard size={17}/>Task queue <span className="cardMeta">{book.pending.length} / 20</span></h2>
      <p className="cardHelp">After the wake phrase, say “queue open Notepad” or “run next”. Tasks stay queued across restarts.</p>
      <div className="cardActions">
        <input className="field" aria-label="Task to queue" maxLength={900} placeholder="Add a task for later" value={text} onChange={e=>edit(e.target.value)}/>
        <button className="osAction" disabled={!text.trim()||book.pending.length>=20} onClick={()=>{
          if(enqueue(text)){edit("");notify("Task queued.")}else notify("Choose Preview or Drive and use up to 900 characters.")
        }}>Add to queue</button>
        {draft&&<button className="textBtn" onClick={()=>edit(draft)}>Use draft</button>}
      </div>
      {notice&&<p role="status" className="cardHelp">{notice}</p>}
      <ol className="itemList">{book.pending.map((q,i)=><li key={q.id}>
        <span>{i+1}. {q.text}</span>
        <button className="textBtn" onClick={()=>load(q.text)}>Review</button>
        <button className="textBtn" onClick={()=>set(b=>({...b,pending:b.pending.filter(x=>x.id!==q.id)}))}>Remove</button>
      </li>)}</ol>
      {book.pending.length>0&&<button type="button" className="osLink" disabled={busy} onClick={next}>Run next</button>}
    </section>
    <section className="card">
      <h2><History size={17}/>Automations</h2>
      <p className="cardHelp">Runs while open, even in the tray. Skips if over 30 minutes late. {kind==="briefing"?"Reads reminder titles aloud.":"Creates a dated, blank text file in Documents."}</p>
      <div className="cardActions">
        <select className="field" aria-label="Daily action" value={kind} onChange={e=>choose(e.target.value as Schedule["kind"])}>
          <option value="briefing">Read my briefing</option><option value="note">Create daily notes</option>
        </select>
        <input className="field" aria-label="Daily time" type="time" value={time} onChange={e=>changeTime(e.target.value)}/>
        <button className="osAction" disabled={!time||(!drive&&kind==="note")} onClick={schedule}>{book.schedules.some(s=>s.kind===kind)?"Update time":"Schedule daily"}</button>
      </div>
      {!drive&&kind==="note"&&<p className="cardHelp">Daily notes require Do it for me mode.</p>}
      <ul className="itemList">{book.schedules.map(s=><li key={s.kind}><span>{s.kind==="briefing"?"Spoken briefing":"Daily notes"} · {new Date(s.due).toLocaleString()}<small>{s.last}</small></span>
        <button className="textBtn" onClick={()=>set(b=>({...b,schedules:b.schedules.filter(x=>x.kind!==s.kind)}))}>Unschedule</button></li>)}</ul>
    </section>
    <section className="card dayMemory">
      <label className="setRow"><div><h2><MessageCircle size={17}/>Conversation memory</h2>
        <p>Keep the last eight completed Drive requests and replies, and count app use locally. Review context before sharing it.</p></div>
        <input type="checkbox" className="setSwitch" aria-label="Remember completed tasks" disabled={a.paused} checked={book.remember}
          onChange={e=>{const remember=e.target.checked;set(b=>({...b,remember}))}}/></label>
      {!a.paused&&book.remember&&<>
        <div className="cardActions">{Object.entries(book.apps).slice(0,5).map(([app,count])=>
          <button className="textBtn" key={app} onClick={()=>load("Open "+app.replace(/\.exe$/,""))}>{app} · {count}</button>)}</div>
        <ul className="itemList">{recent.map(m=><li key={m.id}><span>{m.question}<small>{m.reply}</small></span></li>)}</ul>
      </>}
      {!!book.recent.length&&<button className="osLink" onClick={()=>set(b=>({...b,apps:{},recent:[]}))}>Forget conversations and apps</button>}
    </section>
  </fieldset>
}
