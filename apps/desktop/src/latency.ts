export const goals = {
  onset: ["Mic frame → detection",100],
  speech: ["Speech end → transcript",300],
  navigation: ["Speech end → navigation",300],
  capture: ["Screen capture",100],
  response: ["Model first output",500],
  dispatch: ["Windows input dispatch",100],
  action: ["Speech end → first AI action",2000],
} as const
export type Stage=keyof typeof goals
export type Counts={failed:number;skipped:number;withoutInput:number}
export type Stats={counts?:Counts}&Partial<Record<Stage,{last:number;p95:number;n:number}>>
export type FirstAction={runId:string;capture:number;response:number|null;elapsed:number;input:number}

// Keep only timings in memory. An action can arrive before the IPC reply.
export class Latency {
  private counts:Counts={failed:0,skipped:0,withoutInput:0}
  private terminal=new Set<string>()
  private samples=new Map<Stage,number[]>()
  private pending=new Map<string,number>()
  private early=new Map<string,{event:FirstAction;at:number}>()
  constructor(private publish:(stats:Stats)=>void){}
  record(stage:Stage,ms:number){
    if(!Number.isFinite(ms)||ms<0)return
    this.samples.set(stage,[...(this.samples.get(stage)??[]).slice(-49),Math.round(ms)])
    this.flush()
  }
  count(kind:keyof Counts){
    this.counts[kind]++
    this.flush()
  }
  finished(id:string){
    if(this.pending.delete(id))this.count("withoutInput")
    else {
      if(this.terminal.size>=16)this.terminal.clear()
      this.terminal.add(id)
    }
  }
  end(){
    this.counts.withoutInput+=this.pending.size
    this.pending.clear()
    this.flush()
  }
  private flush(){
    const stats:Stats={counts:{...this.counts}}
    for(const [name,values] of this.samples){
      const sorted=[...values].sort((a,b)=>a-b)
      stats[name]={last:values[values.length-1],p95:sorted[Math.ceil(sorted.length*.95)-1],n:values.length}
    }
    this.publish(stats)
  }
  submitted(id:string,start:number){
    if(this.pending.size>=8)this.end()
    this.pending.set(id,start)
    const early=this.early.get(id)
    if(early){this.early.delete(id);this.action(early.event,early.at)}
    else if(this.terminal.delete(id))this.finished(id)
  }
  action(event:FirstAction,at:number){
    const start=this.pending.get(event.runId)
    if(start===undefined){
      if(this.early.size>=8)this.early.clear()
      this.early.set(event.runId,{event,at})
      return
    }
    this.pending.delete(event.runId)
    this.record("dispatch",event.input)
    this.record("capture",event.capture)
    if(event.response!==null)this.record("response",event.response)
    this.record("action",at-start)
  }
}

export function totals(stats:Stats){
  const c=stats.counts
  return c ? "Request errors "+c.failed+" · Skipped "+c.skipped+" · Runs without observed input "+c.withoutInput : ""
}
