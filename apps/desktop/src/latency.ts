export const goals = {
  onset: ["Mic frame → detection",100],
  speech: ["Speech end → transcript",300],
  navigation: ["Speech end → navigation",2000],
  capture: ["Screen capture",100],
  response: ["Model first output",500],
  action: ["Speech end → first AI action",2000],
} as const
export type Stage=keyof typeof goals
export type Stats=Partial<Record<Stage,{last:number;p95:number;n:number}>>
export type FirstAction={runId:string;capture:number;response:number|null;elapsed:number;input:number}

// Keep only timings in memory. An action can arrive before the IPC reply.
export class Latency {
  private samples=new Map<Stage,number[]>()
  private pending=new Map<string,number>()
  private early=new Map<string,{event:FirstAction;at:number}>()
  constructor(private publish:(stats:Stats)=>void){}
  record(stage:Stage,ms:number){
    if(!Number.isFinite(ms)||ms<0)return
    this.samples.set(stage,[...(this.samples.get(stage)??[]).slice(-49),Math.round(ms)])
    const stats:Stats={}
    for(const [name,values] of this.samples){
      const sorted=[...values].sort((a,b)=>a-b)
      stats[name]={last:values[values.length-1],p95:sorted[Math.ceil(sorted.length*.95)-1],n:values.length}
    }
    this.publish(stats)
  }
  submitted(id:string,start:number){
    if(this.pending.size>=8)this.pending.clear()
    this.pending.set(id,start)
    const early=this.early.get(id)
    if(early){this.early.delete(id);this.action(early.event,early.at)}
  }
  action(event:FirstAction,at:number){
    const start=this.pending.get(event.runId)
    if(start===undefined){
      if(this.early.size>=8)this.early.clear()
      this.early.set(event.runId,{event,at})
      return
    }
    this.pending.delete(event.runId)
    this.record("capture",event.capture)
    if(event.response!==null)this.record("response",event.response)
    this.record("action",at-start)
  }
}
