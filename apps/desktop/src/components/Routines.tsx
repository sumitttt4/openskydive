import {useState} from "react"
import type {Routine} from "../types"

/** Phrases that run several steps. "Good morning" can open Mail, then Calendar. */
export function Routines({routines,save,run}:{routines:Routine[],save:(next:Routine[])=>Promise<void>,run:(phrase:string)=>void}){
  const [editing,setEditing]=useState<number|null>(null)
  const [phrase,setPhrase]=useState("")
  const [steps,setSteps]=useState("")
  const [problem,setProblem]=useState("")
  function edit(index:number){
    const old=routines[index]
    setPhrase(old?.phrase??"");setSteps(old?.steps.join("\n")??"");setProblem("");setEditing(index)
  }
  async function commit(next:Routine[]){
    try{await save(next);setEditing(null)}catch(e){setProblem(String(e))}
  }
  function submit(){
    const list=steps.split("\n").map(s=>s.trim()).filter(Boolean).slice(0,12)
    const name=phrase.trim()
    if(!/[\p{L}\p{N}]/u.test(name)){setProblem("Add the words you'll say.");return}
    if(!list.length){setProblem("Add at least one step.");return}
    const others=routines.filter((r,i)=>i!==editing&&r.phrase.trim().toLowerCase()!==name.toLowerCase())
    if(others.length>=30){setProblem("You can save up to 30 routines.");return}
    void commit([{phrase:name,steps:list},...others])
  }
  const field="w-full rounded-lg bg-subtle p-3 select-text"
  return <details className="rounded-2xl border border-line p-4 text-sm">
    <summary className="cursor-pointer font-medium">Routines{routines.length?` (${routines.length})`:""}</summary>
    <p className="my-3 text-muted">One phrase, several steps. Say “When I say good morning, open Mail then Calendar”, or add one here.</p>
    {routines.map((r,i)=><div key={r.phrase} className="flex gap-4 py-2 border-b border-line items-center">
      <div className="flex-1 min-w-0"><strong className="block">{r.phrase}</strong><span className="text-muted break-words">{r.steps.join(", then ")}</span></div>
      <button onClick={()=>run(r.phrase)} aria-label={`Run ${r.phrase}`}>Run</button>
      <button className="text-muted" onClick={()=>edit(i)} aria-label={`Edit ${r.phrase}`}>Edit</button>
      <button className="text-muted" onClick={()=>void commit(routines.filter((_,n)=>n!==i))} aria-label={`Delete ${r.phrase}`}>Delete</button>
    </div>)}
    {editing===null?<button className="mt-3 text-sky-400" onClick={()=>edit(-1)}>Add routine</button>
      :<form className="mt-4 space-y-3" onSubmit={e=>{e.preventDefault();submit()}}>
        <label className="block">When I say<input className={field} maxLength={60} value={phrase} placeholder="Good morning" onChange={e=>setPhrase(e.target.value)}/></label>
        <label className="block">Do this, one step per line<textarea className={field} rows={4} value={steps} placeholder={"Open Outlook\nOpen Google Calendar"} onChange={e=>setSteps(e.target.value)}/></label>
        <div className="flex gap-4"><button type="submit" className="text-sky-400">Save</button><button type="button" className="text-muted" onClick={()=>setEditing(null)}>Cancel</button></div>
      </form>}
    {problem&&<p role="alert" className="mt-2 text-amber-400">{problem}</p>}
  </details>
}
