import { ArrowRight, Trash2 } from "lucide-react";

interface Props {
  steps:string[];
  edit:(steps:string[])=>void;
  discard:()=>void;
  planning:boolean;
  busy:boolean;
  target:string;
  result:string;
  approve:()=>void;
}

export function TeamPlan({steps,edit,discard,planning,busy,target,result,approve}:Props){
  return <section aria-label="Team handoff" className="rounded-2xl border border-line bg-surface p-4 space-y-3 text-sm">
    <header className="flex items-center justify-between">
      <strong>{planning?"Planner is writing the steps…":steps.length?"Review the plan":"Team task"}</strong>
      {(planning||!!steps.length)&&<button type="button" className="text-xs underline" onClick={discard}>Discard plan</button>}
    </header>
    {result && <p role="status" className="break-words text-sky-500">{result}</p>}
    {!steps.length && <p className="text-muted leading-relaxed">Speak or type one goal. Select Target App and a window, then choose Plan task. Your selected planner receives your goal and included notes. No clicks happen during planning.</p>}
    {steps.map((step,index)=><div key={index} className="flex items-center gap-3">
      <span className="text-xs font-mono text-muted">0{index+1}</span>
      <input aria-label={"Step "+(index+1)} maxLength={400} disabled={busy}
        className="min-w-0 flex-1 rounded-lg border border-line bg-subtle px-3 py-2 select-text"
        value={step} onChange={e=>edit(steps.map((item,i)=>i===index?e.target.value:item))}/>
      <button type="button" disabled={busy||steps.length===1} aria-label={"Remove step "+(index+1)}
        className="text-muted disabled:opacity-30" onClick={()=>edit(steps.filter((_,i)=>i!==index))}><Trash2 size={15}/></button>
    </div>)}
    <p className="text-xs leading-relaxed text-muted">Only the operator controls the PC. The operator and reviewer use remote text models and receive window labels. The reviewer checks the final labels for evidence. Sensitive text may be visible.</p>
    {!!steps.length && <>
      <p className="break-words">{target?"Target · "+target:"Choose Target App and a window above, then regenerate the plan."}</p>
      <p className="text-xs text-muted">Focus that window within five seconds of starting. Review each action before it runs. Double Esc stops the task.</p>
      <button type="button" className="osAction disabled:opacity-40" disabled={!target||busy||steps.some(s=>!s.trim())} onClick={approve}>
        Start reviewed plan <ArrowRight size={15}/>
      </button>
    </>}
  </section>
}
