import {wakeName} from "../wakeName"
import {goals,totals,type Stage,type Stats} from "../latency"
import {useEffect,useRef,useState} from "react"
import {Radio,Square} from "./icons"
import {LiveSession} from "../live"
import {isTauriRuntime} from "../tauriApi"

import {loadAccounts,validateAccount} from "./Providers"
import type {ProviderConfig,WindowTargetInfo} from "../types"
import {LiveOptions,restore} from "./LiveOptions"
import type {Engine} from "../streamSpeech"
import {Buddy} from "./Buddy"

export function LivePanel({device,speechReady,setupSpeech,reminder,hwnd,busy,byok,windows,current,saveStats}:{device?:string;speechReady:boolean;setupSpeech:()=>void;reminder?:(text:string)=>boolean;saveStats?:(stats:Stats)=>void;current:ProviderConfig;windows:WindowTargetInfo[];hwnd:number|null,busy:boolean,byok:boolean}){
  const [continuity,setContinuity]=useState(false)
  const demo=current.modelSpec.startsWith("demo:")
  const [practice,setPractice]=useState(demo)
  const [stats,setStats]=useState<Stats>({})
  const [shortId,setShortId]=useState("")
  const accounts=loadAccounts(current)
  const choices=accounts.rows.filter(a=>a.id!==accounts.active&&!validateAccount(a))
  const [look,setLook]=useState(restore)
  const [engine,setEngine]=useState<Engine>("default")
  const [speechKey,setSpeechKey]=useState("")
  const [idleMinutes,setIdle]=useState(5)
  const [wake,setWake]=useState(false)
  const [natural,setNatural]=useState(false)
  const [tools,setTools]=useState(false)
  const [proposal,setProposal]=useState("")
  const [extra,setExtra]=useState<number[]>([])
  const [readBack,setReadBack]=useState(false)
  const [personality,setPersonality]=useState("Friendly")
  const [memory,setMemory]=useState("")
  const [include,setInclude]=useState(false)
  const schedule=useRef(reminder)
  schedule.current=reminder
  const session=useRef<LiveSession|null>(null)
  const [active,setActive]=useState(false)
  const [openai,setOpenai]=useState(false)
  const [share,setShare]=useState(false)
  const [key,setKey]=useState("")
  const [model,setModel]=useState("gemini-4-live")
  const [message,setMessage]=useState("")
  useEffect(()=>{
    const stop=()=>session.current?.stop()
    window.addEventListener("pagehide",stop)
    return ()=>{window.removeEventListener("pagehide",stop);stop()}
  },[hwnd,byok])
  const needsModel=engine==="default"&&!speechReady&&!share
  const [connected,setConnected]=useState(false)
  function start(){
    if(needsModel||!hwnd||session.current)return
    if(wake&&(share||engine!=="default"||byok)){
      setMessage("For local wake filtering, turn off cloud sharing and select built-in local speech.");return
    }
    if(!isTauriRuntime()){setMessage("Open the Windows app to use Live.");return}
    setStats({});saveStats?.({})
    const live=new LiveSession(setMessage,m=>{
      session.current=null
      setConnected(false)
      setActive(false)
      setMessage(m)
    },{reminder:text=>schedule.current?.(text)??false,idleMinutes,continuity:continuity&&extra.length>0,arrowsOnly:practice,openai,shortModel:choices.find(a=>a.id===shortId),look,engine,speechKey,extra,wake,natural:natural&&!tools,memory:include?memory:"",personality,readBack,tools:share&&tools&&!wake,proposal:setProposal},next=>{setStats(next);saveStats?.(next)})
    session.current=live
    setActive(true)
    setMessage("Connecting microphone…")
    void live.start(hwnd,share?key.trim():"",model.trim(),device).then(()=>{if(session.current===live)setConnected(true)})
    setKey("");setSpeechKey("")
  }
  return <section className="liveVoice">
    <div className="flex items-center gap-3">
      {look.skin!==-1?<Buddy look={look} mood={active?"listening":"idle"}/>:<Radio size={19} className={active?"text-orange-500":"text-sky-500"}/>}
      <strong className="text-[14px] flex-1">Live voice</strong>
      {active?<button className="osAction" onClick={()=>session.current?.stop()}><Square size={13}/> End Live</button>:
        <button className="osAction" disabled={needsModel||!hwnd||busy||(engine==="deepgram"&&!speechKey.trim())||(share&&(!key.trim()||!model.trim()))} onClick={start}>Start Live</button>}
    </div>
    {!active&&needsModel&&<div className="speechSetup"><span>Choose an installed speech model to use local voice.</span><button className="osLink" onClick={setupSpeech}>Set up speech</button></div>}
    {connected&&<p role="status" className="font-semibold text-orange-500">Microphone on · {share?"Sharing screen and audio":wake?"Local wake filter · say Hey "+wakeName():"Live session"} · {idleMinutes?"Auto-stop after "+idleMinutes+" min idle":"Manual stop"}</p>}
    {!active&&<div className="liveFields">
      <label>Speech recognition
        <select className="bg-surface border border-line rounded-lg p-2" value={engine} onChange={e=>setEngine(e.target.value as Engine)}>
          <option value="default">Configured recognizer</option>
          <option value="vosk">Vosk · local streaming</option>
          <option value="deepgram">Deepgram · cloud streaming</option>
        </select>
      </label>
      <label>Stop after inactivity <select className="bg-canvas" value={idleMinutes} onChange={e=>setIdle(Number(e.target.value))}>
      {[1,5,15,30,0].map(n=><option key={n} value={n}>{n===1?"1 minute":n?n+" minutes":"Manual stop"}</option>)}
    </select></label></div>}
    {!active&&!share&&!wake&&!extra.length&&<label className="flex items-center gap-2"><input type="checkbox" disabled={demo} checked={practice} onChange={e=>setPractice(e.target.checked)}/> Rapid arrows · sends arrow keys to the selected window only</label>}
    {!active&&<>
      <LiveOptions look={look} change={v=>{
        setLook(v)
        try{localStorage.setItem("live-look",JSON.stringify(v))}catch{setMessage("Could not save appearance.")}
      }}/>
      {engine==="vosk"&&<p>Requires a trusted Vosk server on 127.0.0.1 port 2700. It receives microphone audio and returns commands.</p>}
      {engine==="deepgram"&&<input className="border border-line rounded-lg p-2 w-full" type="password" autoComplete="off" placeholder="Deepgram key · session only" value={speechKey} onChange={e=>setSpeechKey(e.target.value)}/>}
      {!practice&&<details><summary className="cursor-pointer">Voice, memory and additional windows</summary>
        <div className="grid gap-3 py-3">
        <label><input type="checkbox" checked={wake} onChange={e=>{setWake(e.target.checked);setTools(false)}}/> Require “Hey {wakeName()}” for actions. The mic stays on.</label>
        <label><input type="checkbox" checked={natural} disabled={tools} onChange={e=>setNatural(e.target.checked)}/> Allow direct instructions like “draft a reply” without saying “task”</label>
        <label><input type="checkbox" checked={readBack} onChange={e=>setReadBack(e.target.checked)}/> Read task results using an installed English voice</label>
        <label>Voice style <select className="bg-surface" value={personality} onChange={e=>setPersonality(e.target.value)}>{["Friendly","Brief","Calm","Playful"].map(x=><option key={x}>{x}</option>)}</select></label>
        <label>Simple single-step requests
          <select className="bg-surface p-1 max-w-full" value={shortId} onChange={e=>setShortId(e.target.value)}>
            <option value="">Use active model</option>
            {choices.map(a=><option key={a.id} value={a.id}>{a.name} · {a.modelSpec}</option>)}
          </select>
        </label>
        {shortId&&<p>Short navigation and typing tasks share screenshots with this model. Other tasks use your active model.</p>}
        <textarea className="border border-line rounded-lg p-2" maxLength={450} placeholder="Session preferences · use Assistant to save encrypted notes" value={memory} onChange={e=>{setMemory(e.target.value)}}/>
        <label><input type="checkbox" checked={include} onChange={e=>setInclude(e.target.checked)}/> Include preferences in planner requests and history</label>
        <button className="text-left" onClick={()=>{setMemory("");setInclude(false);localStorage.removeItem("live-preferences")}}>Clear preferences and legacy local copy</button>
        <p>Allow up to four more windows. Live follows focus between tasks. A connected Live model can see all selected windows in one conversation.</p>
        {!!extra.length&&<label><input type="checkbox" checked={continuity} onChange={e=>setContinuity(e.target.checked)}/> Carry the last three task requests across selected windows. These requests go to the next planner and its run history. Previous screenshots are not attached.</label>}
        <div className="max-h-32 overflow-auto">{windows.filter(w=>w.hwnd!==hwnd).map(w=><label key={w.hwnd} className="block truncate"><input type="checkbox" checked={extra.includes(w.hwnd)} disabled={extra.length>=4&&!extra.includes(w.hwnd)} onChange={e=>{setContinuity(false);setExtra(e.target.checked?[...extra,w.hwnd]:extra.filter(h=>h!==w.hwnd))}}/> {w.appExe} · {w.title}</label>)}</div>
        </div>
      </details>}
    </>}
    {proposal&&<div className="border border-line rounded-xl p-3 space-y-2"><p>Gemini suggests a task. Review before returning to the window.</p><p className="break-words">{proposal}</p>
      <button className="osAction" onClick={()=>session.current?.approve(true)}>Approve task</button> <button onClick={()=>session.current?.approve(false)}>Dismiss</button></div>}
    {share&&!active&&!wake&&!openai&&<label className="block"><input type="checkbox" checked={tools} onChange={e=>{setTools(e.target.checked);setNatural(false)}}/> Let Gemini suggest tasks for review</label>}
    {!practice&&!active && <label className="flex gap-2 items-center"><input type="checkbox" checked={share} onChange={e=>{setShare(e.target.checked);setTools(false)}}/> Talk to a Live model about the screen</label>}
    {share&&!active&&<select className="bg-surface p-2" aria-label="Live provider" value={openai?"openai":"gemini"} onChange={e=>{
      const useOpenAI=e.target.value==="openai"
      setOpenai(useOpenAI);setKey("");setTools(false);setModel(useOpenAI?"gpt-realtime-2.1":"gemini-4-live")
    }}><option value="gemini">Gemini Live</option><option value="openai">OpenAI Realtime</option></select>}
    {share && <p className="text-muted">{openai?"OpenAI":"Gemini"} receives live microphone audio and changed images of the selected window area, including anything covering it. Use headphones. API charges may apply.</p>}
    {share&&!active&&<div className="flex gap-2">
      <input className="min-w-0 flex-1 rounded-lg border border-line p-2" type="password" autoComplete="off" aria-label="Live API key" value={key} onChange={e=>setKey(e.target.value)} placeholder="API key · session only"/>
      <input className="min-w-0 flex-1 rounded-lg border border-line p-2" aria-label="Live model" value={model} onChange={e=>setModel(e.target.value)}/>
    </div>}
    {active&&<p>Say “stop” or press Esc twice to end Live.</p>}
    <details><summary>Voice commands and examples</summary>
    {practice?<p>Focus your test window. Say “left, down, left, up, left, down, right” as separate words in five seconds. Say “stop” to finish. Check the received order in the target and compare Live timings below. Only the configured recognizer uses the shorter pause.</p>:<p className="text-muted">Focus the selected window. Say “left”, “scroll down”, “go to the top” (Home), “go to the bottom” (End) or “task draft a reply”. Say “instead” followed by a correction. Say “stop” or press Esc twice to end.</p>}
    {!practice && <p className="text-muted">Try “remind me in 5 minutes to stretch”. Say “stop task” to interrupt a run and keep listening, or “stop” to end Live. In a supported browser, try “next tab”, “previous tab”, “address bar”, “find on page”, “zoom in”, “zoom out” or “reset zoom”.</p>}
    </details>
    <p className="text-muted">{engine==="deepgram"?"Deepgram receives continuous audio while focused.":engine==="vosk"?"Streaming to local Vosk.":byok?"Your speech provider receives each voice clip.":"Speech recognition runs locally."} {practice?"No planner or screen sharing in this mode.":"Tasks share screenshots with your selected planner and save requests in history. Navigation uses arrows, Page Up, Page Down, Home and End."}</p>
    <details className="liveTiming">
      <summary className="cursor-pointer font-medium">Live timings · {stats.action ? stats.action.last+" ms to first AI action" : stats.navigation ? stats.navigation.last+" ms to navigate" : "waiting for input"}</summary>
      <p>{totals(stats)}</p>
      <p>Collect 20 navigation and 20 AI inputs separately. Check the actual result in the window after each attempt. A missed command may produce no timing sample.</p>
      <table className="w-full my-3 text-right tabular-nums">
        <thead><tr><th className="text-left">Stage · ms</th><th>Last</th><th>P95</th><th>Goal</th><th>Runs</th></tr></thead>
        <tbody>{(Object.keys(goals) as Stage[]).map(k=>{
          const row=stats[k], [name,target]=goals[k]
          return <tr key={k}><td className="text-left py-1">{name}</td><td>{row?.last??"—"}</td>
            <td className={row&&row.p95>target?"text-orange-500":""}>{row?.p95??"—"}</td>
            <td>{target}</td><td>{row?.n??0}</td></tr>
        })}</tbody>
      </table>
      <p className="text-muted">Last 50 samples per stage in this Live session. Mic timing estimates frame buffering and delivery. AI timing includes approvals and counts successful input only. Task submission, previews and read-only replies do not count as actions.</p>
    </details>
    <div role="status" className="break-words">{message||(!hwnd?"Select a window above.":needsModel?"Microphone off":"Ready · microphone off")}</div>
  </section>
}
