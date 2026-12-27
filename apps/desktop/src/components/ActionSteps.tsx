import {memo} from "react"
import {CheckCircle2, ChevronDown, Eye, Pause, XCircle} from "./icons"
import type {AgentStepEvent} from "../types"

const labels = {
  error:"Failed", denied:"Blocked", executed:"Done", previewed:"Preview",
  awaiting_confirm:"Needs approval", skipped:"Skipped",
}

// Approval and execution can arrive as two updates for the same step.
export function updateSteps(previous:AgentStepEvent[], next:AgentStepEvent) {
  if(previous[0]?.runId!==next.runId)return [next]
  return [next,...previous.filter(s=>s.stepIndex!==next.stepIndex)]
    .sort((a,b)=>b.stepIndex-a.stepIndex)
}

const Step = memo(function Step({step:s}:{step:AgentStepEvent}){
  const Icon = s.status==="error"||s.status==="denied" ? XCircle :
    s.status==="executed" ? CheckCircle2 : s.status==="previewed" ? Eye : Pause
  return <details data-result={s.status}>
    <summary>
      <span className="stepIndex">{String(s.stepIndex).padStart(2,"0")}</span>
      <span className="stepLabel">{s.label}</span>
      <span className="stepState"><Icon size={15}/>{labels[s.status]??s.status}</span>
      <ChevronDown size={14}/>
    </summary>
    <div className="stepInfo">
      <code>{s.raw}</code>
      <span>Capture {s.captureMs} ms · Dispatch {s.dispatchMs} ms</span>
    </div>
  </details>
})

export const ActionSteps = memo(function ActionSteps({steps}:{steps:AgentStepEvent[]}){
  return <section className="actionSteps" aria-label="Steps, newest first" key={steps[0]?.runId}>
    {steps.map(s=><Step key={s.stepIndex} step={s}/>)}
  </section>
})
