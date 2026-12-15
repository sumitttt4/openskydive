import {useEffect,useRef,useState} from "react"
import {Radio,Square} from "lucide-react"
import {LiveSession} from "../live"
import {isTauriRuntime} from "../tauriApi"

export function LivePanel({hwnd,busy,byok}:{hwnd:number|null,busy:boolean,byok:boolean}){
  const session=useRef<LiveSession|null>(null)
  const [active,setActive]=useState(false)
  const [share,setShare]=useState(false)
  const [key,setKey]=useState("")
  const [model,setModel]=useState("gemini-4-live")
  const [message,setMessage]=useState("")
  useEffect(()=>{
    const stop=()=>session.current?.stop()
    window.addEventListener("pagehide",stop)
    return ()=>{window.removeEventListener("pagehide",stop);stop()}
  },[hwnd,byok])
  function start(){
    if(!hwnd||session.current)return
    if(!isTauriRuntime()){setMessage("Open the Windows app to use Live.");return}
    const live=new LiveSession(setMessage,m=>{
      session.current=null
      setActive(false)
      setMessage(m)
    })
    session.current=live
    setActive(true)
    setMessage("Connecting microphone…")
    void live.start(hwnd,share?key.trim():"",model.trim())
    setKey("")
  }
  return <section className="rounded-2xl border border-line bg-surface p-4 space-y-3 text-[12px]">
    <div className="flex items-center gap-3">
      <Radio size={19} className={active?"text-orange-500":"text-sky-500"}/>
      <strong className="text-[14px] flex-1">Live voice</strong>
      {active?<button className="osAction" onClick={()=>session.current?.stop()}><Square size={13}/> End Live</button>:
        <button className="osAction" disabled={!hwnd||busy||(share&&(!key.trim()||!model.trim()))} onClick={start}>Start Live</button>}
    </div>
    <p className="text-muted">Focus the selected window. Say “left”, “scroll down” or “task draft a reply”. Say “instead” followed by a correction. Say “stop” or press Esc twice to end.</p>
    {!active && <label className="flex gap-2 items-center"><input type="checkbox" checked={share} onChange={e=>setShare(e.target.checked)}/> Talk to Gemini Live about the screen</label>}
    {share && <p className="text-muted">Gemini receives live microphone audio and changed images of the selected window area, including anything covering it. Use headphones. API charges may apply.</p>}
    {share&&!active&&<div className="flex gap-2">
      <input className="min-w-0 flex-1 rounded-lg border border-line p-2" type="password" autoComplete="off" aria-label="Gemini Live API key" value={key} onChange={e=>setKey(e.target.value)} placeholder="Gemini API key · session only"/>
      <input className="min-w-0 flex-1 rounded-lg border border-line p-2" aria-label="Live model" value={model} onChange={e=>setModel(e.target.value)}/>
    </div>}
    <p className="text-muted">{byok?"Your speech provider receives each voice clip.":"Speech recognition runs locally."} Tasks share screenshots with your selected planner and save requests in history. Navigation uses arrow and page keys.</p>
    <div role="status" className="break-words">{message||(!hwnd?"Select a window above.":"Ready · microphone off")}</div>
  </section>
}
