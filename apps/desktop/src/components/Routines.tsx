import {invoke} from "@tauri-apps/api/core"
import {useEffect,useState} from "react"
import type {Routine} from "../types"

export function parseSharedRoutine(raw:string):Routine {
  if(raw.length>32000)throw Error("Routine is too large.")
  const item=JSON.parse(raw)
  if(!item||typeof item.phrase!=="string"||!item.phrase.trim()||item.phrase.length>60||
    !Array.isArray(item.steps)||!item.steps.length||item.steps.length>12||
    [item.phrase,...item.steps].some(s=>typeof s!=="string"||!s.trim()||s.length>300||/[\x00-\x1f\u202a-\u202e\u2066-\u2069]/u.test(s)))
    throw Error("Choose a routine with one phrase and up to 12 plain-text steps.")
  return {phrase:item.phrase,steps:item.steps}
}

/** Phrases that run several steps. "Good morning" can open Mail, then Calendar. */
export function Routines({routines,save,run}:{routines:Routine[],save:(next:Routine[])=>Promise<void>,run:(phrase:string)=>void}){
  const [editing,setEditing]=useState<number|null>(null)
  const [phrase,setPhrase]=useState("")
  const [steps,setSteps]=useState("")
  const [problem,setProblem]=useState("")
  const [imported,setImported]=useState(false)
  const [recording,record]=useState(false)
  useEffect(()=>{
    if(!recording)return
    let stopped=false,previous="",timer:number
    const limit=window.setTimeout(()=>record(false),60000)
    async function sample(){
      try{
        const app=await invoke<string|null>("demonstrated_app")
        if(stopped)return
        if(app&&app!==previous){
          previous=app
          setSteps(old=>[...old.split("\n").filter(Boolean),"Open "+app].slice(0,12).join("\n"))
        }
        timer=window.setTimeout(sample,500)
      }catch{
        if(!stopped){setProblem("Open the Windows app to demonstrate a routine.");record(false)}
      }
    }
    void sample()
    return ()=>{stopped=true;clearTimeout(timer);clearTimeout(limit)}
  },[recording])
  async function importRoutine(file:File){
    try{
      if(file.size>32000)throw Error("Routine is too large.")
      const item=parseSharedRoutine(await file.text())
      edit(-1);setImported(true);setPhrase(item.phrase);setSteps(item.steps.join("\n"))
    }catch(e){setProblem(e instanceof SyntaxError?"Choose a JSON routine.":String(e))}
  }
  function edit(index:number){
    setImported(false)
    const old=routines[index]
    setPhrase(old?.phrase??"");setSteps(old?.steps.join("\n")??"");setProblem("");setEditing(index)
  }
  async function commit(next:Routine[]){
    try{await save(next);setEditing(null)}catch(e){setProblem(String(e))}
  }
  function submit(){
    if(recording)return
    const list=steps.split("\n").map(s=>s.trim()).filter(Boolean)
    if(list.length>12||list.some(s=>s.length>300)){setProblem("Use up to 12 steps of 300 characters each.");return}
    const name=phrase.trim()
    if(!/[\p{L}\p{N}]/u.test(name)){setProblem("Add the words you'll say.");return}
    if(!list.length){setProblem("Add at least one step.");return}
    if(imported&&routines.some((r,i)=>i!==editing&&r.phrase.trim().toLowerCase()===name.toLowerCase())&&
      !confirm("Replace the routine with this phrase?"))return
    const others=routines.filter((r,i)=>i!==editing&&r.phrase.trim().toLowerCase()!==name.toLowerCase())
    if(others.length>=30){setProblem("You can save up to 30 routines.");return}
    void commit([{phrase:name,steps:list},...others])
  }
  const field="w-full rounded-lg bg-subtle p-3 select-text"
  return <details onToggle={e=>{if(!e.currentTarget.open)record(false)}} className="rounded-2xl border border-line p-4 text-sm">
    <summary className="cursor-pointer font-medium">Routines{routines.length?` (${routines.length})`:""}</summary>
    <p className="my-3 text-muted">One phrase, several steps. Say “When I say good morning, open Mail then Calendar”, or add one here.</p>
    {routines.map((r,i)=><div key={r.phrase} className="flex gap-4 py-2 border-b border-line items-center">
      <div className="flex-1 min-w-0"><strong className="block">{r.phrase}</strong><span className="text-muted break-words">{r.steps.join(", then ")}</span></div>
      <a download="routine.json" href={"data:application/json;charset=utf-8,"+encodeURIComponent(JSON.stringify(r,null,2))}>Export</a>
      <button disabled={recording} onClick={()=>run(r.phrase)} aria-label={`Run ${r.phrase}`}>Run</button>
      <button className="text-muted" disabled={recording} onClick={()=>edit(i)} aria-label={`Edit ${r.phrase}`}>Edit</button>
      <button className="text-muted" disabled={recording} onClick={()=>void commit(routines.filter((_,n)=>n!==i))} aria-label={`Delete ${r.phrase}`}>Delete</button>
    </div>)}
    {editing===null?<><button className="mt-3 text-sky-400" onClick={()=>edit(-1)}>Add routine</button>
      <label className="ml-4 cursor-pointer">Import to review<input className="sr-only" type="file" accept=".json" onChange={e=>{
        const f=e.target.files?.[0];e.target.value="";if(f)void importRoutine(f)
      }}/></label></>
      :<form className="mt-4 space-y-3" onSubmit={e=>{e.preventDefault();submit()}}>
        {imported&&<p role="status">Review every step before saving. A saved phrase can run by voice.</p>}
        <p className="text-muted">Demonstrate by switching between supported apps for up to one minute. Only app names are recorded, up to 12 steps. Review before saving.</p>
        <button type="button" className="osLink" onClick={()=>record(!recording)}>{recording?"Stop recording apps":"Demonstrate app switches"}</button>
        <label className="block">When I say<input className={field} maxLength={60} value={phrase} placeholder="Good morning" onChange={e=>setPhrase(e.target.value)}/></label>
        <label className="block">Do this, one step per line<textarea className={field} rows={4} value={steps} placeholder={"Open Outlook\nOpen Google Calendar"} onChange={e=>setSteps(e.target.value)}/></label>
        <div className="flex gap-4"><button disabled={recording} type="submit" className="text-sky-400">Save</button><button type="button" className="text-muted" onClick={()=>{record(false);setEditing(null)}}>Cancel</button></div>
      </form>}
    {problem&&<p role="alert" className="mt-2 text-amber-400">{problem}</p>}
  </details>
}
