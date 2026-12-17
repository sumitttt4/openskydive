import {useEffect,useRef,useState} from "react"
import {Activity, CheckCircle2, CircleAlert, Copy, Mic, Monitor, Cpu, Radio} from "lucide-react"
import {api,isTauriRuntime,listenEvent} from "../tauriApi"
import {goals,totals,type Stats,type Stage} from "../latency"
import type {AppSettings, ModelDescriptor, PerformanceMetrics, RmsPayload} from "../types"

type Check="mic"|"speech"|"provider"|"screen"
type Result={ok:boolean; detail:string; ms?:number}
type Results=Partial<Record<Check,Result>>
export function safeReport(results:Results,stats:Stats){
  const lines:string[]=[]
  for(const key of ["mic","speech","provider","screen"] as const){
    const r=results[key]
    if(r)lines.push([key,r.ok?"pass":"needs attention",Number.isFinite(r.ms)?r.ms+" ms":""].join(" ").trim())
  }
  for(const k of Object.keys(goals) as Stage[]){
    const r=stats[k]
    if(r)lines.push(k+" p95 "+Number(r.p95)+" ms ("+Number(r.n)+" samples)")
  }
  if(stats.counts)lines.push(totals(stats))
  return lines.join("\n")
}

interface Props{
  settings:AppSettings
  models:ModelDescriptor[]
  stats:Stats
  lastMetrics?:PerformanceMetrics|null
  busy:boolean
  update:(s:AppSettings)=>void
  refresh:(models:ModelDescriptor[])=>void
  go:(page:"models"|"voice"|"console")=>void
}

export function Diagnostics({settings,models,stats,lastMetrics,busy,update,refresh,go}:Props){
  const [results,set]=useState<Results>({})
  const [job,run]=useState<Check|null>(null)
  const [level,meter]=useState(0)
  const [feedback,say]=useState("")
  const [report,show]=useState("")
  const mounted=useRef(false)
  const end=useRef<(()=>void)|null>(null)
  useEffect(()=>{mounted.current=true;return ()=>{mounted.current=false;end.current?.()}},[])
  const local=models.find(m=>m.id===settings.activeModelId)
  const recommended=models.find(m=>m.recommended&&m.runtimeReady)??models.find(m=>m.runtimeReady)
  const cloud=settings.byok.enabled
  const ready=cloud||!!(local?.installed&&local.runtimeReady)
  const demo=settings.agent.modelSpec.startsWith("demo:")
  const locked=busy||job!==null
  async function test(key:Check,work:()=>Promise<Result>){
    if(locked)return
    say("");show("");run(key)
    try{
      if(!isTauriRuntime())throw new Error("Open the installed Windows app.")
      const result=await work()
      if(mounted.current)set(old=>({...old,[key]:result}))
    }catch{
      const detail=!isTauriRuntime()?"Open the installed Windows app.":({
        mic:"Check Windows microphone access and your selected device.",
        provider:"Open Providers to check the account, model or CLI.",
        speech:"Check your network, disk space and speech runtime.",
        screen:"Check screen access and try again."
      })[key]
      if(mounted.current)set(old=>({...old,[key]:{ok:false,detail}}))
    }finally{if(mounted.current)run(null)}
  }
  async function microphone(){
    let peak=0
    meter(0)
    const off=await listenEvent<RmsPayload>("mictest://rms",p=>{
      if(!mounted.current)return
      peak=Math.max(peak,p.rms)
      meter(Math.min(100,Math.round(p.rms*600)))
    })
    try{
      if(!mounted.current)throw Error()
      await api.startMicTest(settings.inputDevice)
      if(mounted.current)await new Promise<void>(resolve=>{
        const timer=setTimeout(resolve,4000)
        end.current=()=>{clearTimeout(timer);resolve()}
      })
    }finally{
      end.current=null
      off()
      await api.stopMicTest()
    }
    return {ok:peak>.013,detail:peak>.013?"Audio detected.":"No clear signal. Check your input device and speak closer."}
  }
  async function install(){
    if(!recommended)throw Error()
    const m=recommended.installed?recommended:await api.downloadModel(recommended.id)
    if(!m.installed||!m.runtimeReady)throw Error()
    const list=await api.listModels()
    if(!mounted.current)throw Error()
    refresh(list)
    const latest=await api.getSettings()
    if(!mounted.current||latest.byok.enabled||latest.activeModelId!==settings.activeModelId)throw Error()
    update(await api.updateSettings({...latest,activeModelId:m.id}))
    return {ok:true,detail:"Speech model installed and active."}
  }
  async function provider(){
    const {modelSpec,apiKey,baseUrl}=settings.agent
    const start=performance.now()
    await api.agentTestProvider({modelSpec,apiKey,baseUrl})
    const ms=Math.round(performance.now()-start)
    return {ok:true,ms,detail:(/^(opencode|claude-cli):/.test(modelSpec)?"Text response verified":"Connection check passed")+" · "+ms+" ms"}
  }
  async function capture(){
    const {frame,inspection}=await api.agentCapturePreview(null)
    if(!frame.jpegBase64||!frame.width||!frame.height)throw Error()
    return {ok:true,ms:frame.captureMs,detail:frame.captureMs+" ms · "+inspection.elements.length+" controls detected"}
  }
  const rows=[
    ["mic",Mic,"Microphone","Speak for four seconds. Audio stays on this PC.","Test mic",microphone],
    ["speech",Radio,"Speech recognition",cloud?"Cloud speech is enabled.":ready?local!.name+" is active.":"Install a local model to use Speak.",
      ready||!recommended?"Voice settings":recommended.installed?"Activate model":"Install · "+recommended.diskSizeMb+" MB",install],
    ["provider",Cpu,"Task provider",demo?"Offline demo only. Connect a model to perform tasks.":"Tests your selected provider. API charges may apply.",demo?"Connect":"Test provider",provider],
    ["screen",Monitor,"Screen capture","Captures one desktop frame locally. Nothing is saved or sent.","Test capture",capture]
  ] as const
  return <section className="max-w-3xl mx-auto space-y-5 text-sm">
    <header><h1 className="font-display text-[26px]">Diagnostics</h1>
      <p className="text-muted mt-1">Check one thing at a time. These tests never click or type in another app.</p></header>
    <div className="border border-line rounded-2xl bg-surface divide-y divide-line">
      {rows.map(([key,Icon,title,hint,label,work])=>{
        const r=results[key]
        return <div key={key} className="flex gap-3 items-center p-4">
          <Icon size={18} className="text-muted"/>
          <div className="flex-1 min-w-0"><strong>{title}</strong>
            <p className="text-xs text-muted mt-1">{hint}</p>
            {job==="mic"&&key==="mic"&&<progress aria-label="Mic level" max={100} value={level}/>}
            {r&&<p role="status" className="mt-2 flex items-center gap-1 text-xs">{r.ok?<CheckCircle2 size={14} className="text-emerald-500"/>:<CircleAlert size={14} className="text-orange-500"/>}{r.detail}</p>}
          </div>
          <button className="osLink disabled:opacity-50" disabled={locked} onClick={()=>{
            if(key==="provider"&&demo)return go("models")
            if(key==="speech"&&(ready||!recommended))return go("voice")
            void test(key,work)
          }}>{job===key?key==="mic"?"Listening…":"Checking…":label}</button>
        </div>
      })}
    </div>
    {lastMetrics && (
      <div className="rounded-2xl border border-line bg-surface p-4 space-y-2">
        <strong className="flex items-center justify-between gap-2">
          <span>Last task timing</span>
          <span className="font-mono text-xs text-muted">{lastMetrics.strategy} · {lastMetrics.totalMs} ms</span>
        </strong>
        <div className="grid grid-cols-2 sm:grid-cols-3 gap-2 text-xs">
          <div className="rounded-lg bg-subtle px-2.5 py-1.5"><span className="text-muted block">Routing</span><span className="font-mono">{lastMetrics.intentRoutingMs} ms</span></div>
          <div className="rounded-lg bg-subtle px-2.5 py-1.5"><span className="text-muted block">Capture</span><span className="font-mono">{lastMetrics.screenCaptureMs} ms</span></div>
          <div className="rounded-lg bg-subtle px-2.5 py-1.5"><span className="text-muted block">Accessibility</span><span className="font-mono">{lastMetrics.accessibilityMs} ms</span></div>
          <div className="rounded-lg bg-subtle px-2.5 py-1.5"><span className="text-muted block">First token</span><span className="font-mono">{lastMetrics.providerFirstTokenMs} ms</span></div>
          <div className="rounded-lg bg-subtle px-2.5 py-1.5"><span className="text-muted block">Execution</span><span className="font-mono">{lastMetrics.executionMs} ms</span></div>
          <div className="rounded-lg bg-subtle px-2.5 py-1.5"><span className="text-muted block">Turns</span><span className="font-mono">{lastMetrics.modelTurns}</span></div>
        </div>
      </div>
    )}
    <div className="rounded-2xl border border-line p-4 space-y-2">
      <strong className="flex items-center gap-2"><Activity size={16}/> Last Live session</strong>
      <p>{totals(stats)}</p>
      {!Object.keys(stats).length?<p className="text-muted">In Mission Control, select Target App and a window. Start Live, focus that window and say “scroll down”. Say “stop” to end.</p>:
        (Object.keys(goals) as Stage[]).map(k=>stats[k]&&<div className="flex justify-between" key={k}><span>{goals[k][0]}</span><span>P95 {stats[k]!.p95} ms · {stats[k]!.n} samples</span></div>)}
      <button className="osLink" disabled={locked} onClick={()=>go("console")}>Open Mission Control →</button>
    </div>
    <button className="osLink" disabled={locked} onClick={async()=>{
      try {show(await api.diagnosticsReport()+"\n"+safeReport(results,stats));say("")}
      catch{say("Report unavailable. Open the Windows app.")}
    }}>Preview diagnostics report</button>
    {report&&<><pre className="select-text whitespace-pre-wrap text-xs rounded-xl bg-subtle p-4">{report}</pre>
      <button className="osAction" onClick={async()=>{try{await navigator.clipboard.writeText(report);say("Copied.")}catch{say("Select the report above and copy it manually.")}}}><Copy size={14}/> Copy report</button></>}
    <p role="status" className="text-muted">{feedback}</p>
  </section>
}
