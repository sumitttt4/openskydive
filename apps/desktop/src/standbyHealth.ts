// A step can arrive before agentStartRun resolves. Match by run id, never task text.
export class StandbyHealth {
  private starts = new Map<string, number>()
  private early = new Map<string, number>()
  private samples: number[] = []
  retries = 0
  private frames=0
  private submissions=0
  private observed=0
  frame(){this.frames++}
  exportReport(){
    return JSON.stringify({
      ...this.report(),
      audioSeconds:this.frames/50,
      submittedRuns:this.submissions,
      observedLocalActions:this.observed,
      recentSpeechEndToLocalStepMs:this.samples,
    },null,2)
  }
  private bounded(map:Map<string,number>,id:string,time:number) {
    if (map.size >= 32) map.delete(map.keys().next().value!)
    map.set(id,time)
  }
  submitted(id:string, end:number) {
    this.submissions++
    this.bounded(this.starts,id,end)
    const at=this.early.get(id)
    if(at!==undefined)this.executed(id,at)
  }
  executed(id:string, at:number) {
    const end=this.starts.get(id)
    if(end===undefined){this.bounded(this.early,id,at);return}
    this.starts.delete(id)
    this.early.delete(id)
    if(at<end)return
    this.observed++
    this.samples=[...this.samples.slice(-49),Math.round(at-end)]
  }
  report(){
    const sorted=[...this.samples].sort((a,b)=>a-b)
    return {n:sorted.length,p95:sorted[Math.ceil(sorted.length*.95)-1],retries:this.retries}
  }
}
