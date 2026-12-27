import { providerProblem } from "./providerFeedback";
import { AlertCircle, CheckCircle2, Info } from "./icons";

import { useState, useEffect, useRef } from "react";
import { ArrowRight, Check, ChevronRight, Cpu, Globe, KeyRound, Monitor, Plus, Search, Server, MessageCircle, Terminal, AudioLines, Unplug, X } from "./icons";
import { api, isTauriRuntime } from "../tauriApi";
import type { ProviderConfig } from "../types";
import { AiLogo } from "./AiLogo";

const agents={opencode:"OpenCode",cursor:"Cursor",antigravity:"Antigravity",devin:"Devin",custom:"Custom ACP"};
const choices = [
  ["chatgpt", "ChatGPT", "Browser sign-in · Plus or Pro", "", ""],
  ["anthropic", "Claude", "API key · separate Anthropic billing", "", ""],
  ["gemini", "Gemini", "Google AI", "", "gemini-2.5-flash"],
  ["codex","Codex CLI","Use an installed Codex session","","codex"],
  ["acp","Local ACP agent","Cursor · OpenCode · Antigravity · Devin","","opencode"],
  ["openai", "OpenAI API", "Separate API billing", "https://api.openai.com/v1", "gpt-4o"],
  ["openrouter", "OpenRouter", "Hosted vision models", "https://openrouter.ai/api/v1", "google/gemini-2.5-flash"],
  ["swooplet","Swooplet","Offline · single actions via llama.cpp","","omni-2b"],
  ["ollama", "Ollama", "Local server", "http://localhost:11434/v1", "qwen2.5vl:7b"],
  ["lmstudio", "LM Studio", "Local server", "http://localhost:1234/v1", ""],
  ["openai-compatible", "Custom endpoint", "OpenAI-compatible server, including vLLM", "", ""],
  ["claude-cli","Claude CLI","Uses installed Claude Code · API billing","","sonnet"],
  ["opencode", "OpenCode", "Free text models · no login", "", ""],
] as const;

type Account = ProviderConfig & { id: string; name: string };
const demo: Account = { id:"demo", name:"Offline demo", modelSpec:"demo:scripted", apiKey:"", baseUrl:"" };
const key = "openskydive.accounts.v1";
// Store only labels and endpoints in WebView storage. The native agent owns its active key.
const session = new Map<string, string>();
const vendor = (spec:string) => spec.split(":")[0].toLowerCase();
const model = (spec:string) => spec.slice(spec.indexOf(":")+1);
const fixed = (id:string) => ["gemini","openai","anthropic","openrouter"].includes(id);
export const providerName = (spec:string) => spec.split("/")[0]==="acp:antigravity" ? "Antigravity" : choices.find(c=>c[0]===vendor(spec))?.[1] ?? vendor(spec);
const reference = (value:string) => /^oauth:[0-9a-f-]{36}$/.test(value);
type Model = {id:string;label:string};
const clean = (a: Account) => ({id:a.id, name:a.name, modelSpec:a.modelSpec, baseUrl:a.baseUrl,connection:reference(a.apiKey)?a.apiKey:undefined});
const fingerprint = (a:Account) => JSON.stringify(clean(a));

export function loadAccounts(current: ProviderConfig) {
  let rows: Account[] = [];
  let active = demo.id;
  try {
    const saved = JSON.parse(localStorage.getItem(key) || "{}");
    rows = saved.rows.filter((a:Account)=>[a.id,a.name,a.modelSpec,a.baseUrl].every(x=>typeof x==="string") && a.id !== demo.id)
      .map((a:Account & {connection?:string})=>({...clean(a),apiKey:a.connection && reference(a.connection) ? a.connection : session.get(fingerprint(a)) || ""}));
    active = saved.active;
  } catch { rows=[]; }
  if (["demo","fake"].includes(vendor(current.modelSpec))) return {rows, active:demo.id};
  const found = rows.find(a=>a.id===active && a.modelSpec===current.modelSpec && a.baseUrl===current.baseUrl);
  if (found) found.apiKey=current.apiKey;
  else {
    const id = crypto.randomUUID();
    rows.unshift({id, name:providerName(current.modelSpec), modelSpec:current.modelSpec, baseUrl:current.baseUrl, apiKey:current.apiKey});
    active=id;
  }
  return {rows, active};
}

export function validateAccount(a:Account) {
  if(vendor(a.modelSpec)==="swooplet") return a.name.trim() && a.modelSpec==="swooplet:omni-2b" && !a.apiKey && !a.baseUrl?"":"Use Swooplet without a key or custom endpoint.";
  if(["codex","acp"].includes(vendor(a.modelSpec))){
    const valid=/^acp:antigravity[/][a-zA-Z0-9._:/-]{1,160}$/.test(a.modelSpec) || a.modelSpec==="codex:codex" || (vendor(a.modelSpec)==="acp"&&Object.hasOwn(agents,model(a.modelSpec)));
    return valid&&a.name.trim()&&!a.apiKey&&!a.baseUrl?"":"Choose an installed agent without an API key or server URL.";
  }
  if (vendor(a.modelSpec)==="claude-cli") {
    return a.name.trim() && !a.apiKey && !a.baseUrl && ["sonnet","haiku","opus"].includes(model(a.modelSpec))
      ? "" : "Select a supported Claude CLI model.";
  }
  if (vendor(a.modelSpec)==="opencode") {
    return a.name.trim() && !a.apiKey && !a.baseUrl && /^opencode\/[a-zA-Z0-9._-]+-free$/.test(model(a.modelSpec))
      ? "" : "Connect OpenCode and choose a free model.";
  }
  if (vendor(a.modelSpec)==="chatgpt") {
    if (!reference(a.apiKey)) return "Continue with ChatGPT first.";
    if (!a.name.trim() || !model(a.modelSpec)) return "Choose a model and name this account.";
    return "";
  }
  if (!a.name.trim() || !model(a.modelSpec).trim() || model(a.modelSpec)==="your-model-id") return "Enter an account name and a vision model ID.";
  const id=vendor(a.modelSpec);
  if (fixed(id) && !a.apiKey.trim()) return "Enter your provider API key.";
  if (!fixed(id) || id==="openai") {
    try {
      const u=new URL(a.baseUrl);
      const local=["localhost","127.0.0.1","[::1]"].includes(u.hostname);
      if ((u.protocol!=="https:" && !(local && u.protocol==="http:")) || u.username || u.password || u.search || u.hash)
        return "Use HTTPS or a local HTTP server without credentials, query parameters or fragments.";
    } catch { return "Enter a valid server URL, including the protocol."; }
  }
  return "";
}

type Tone = "info" | "success" | "error";
function Feedback({tone, text}:{tone:Tone; text:string}) {
  const Icon = tone==="success" ? CheckCircle2 : tone==="error" ? AlertCircle : Info;
  return <div className="providerFeedback" data-tone={tone} role={tone==="error"?"alert":"status"}>
    <Icon aria-hidden="true" size={16}/><span>{text}</span>
  </div>;
}

type Props = { current:ProviderConfig; busy:boolean; apply:(config:ProviderConfig)=>Promise<void>; done:()=>void; onboarding:boolean;
  /** Inside the welcome flow: keep the long provider list behind "More providers". */
  compact?:boolean };
export function Providers({current,busy,apply,done,onboarding,compact}:Props) {
  const [{rows,active},setList]=useState(()=>loadAccounts(current));
  const [query,search]=useState("");
  const [more,showMore]=useState(false);
  const [draft,edit]=useState<Account|null>(null);
  const [pending,wait]=useState(false);
  const [message,setMessage]=useState("");
  const [tone,setTone]=useState<Tone>("info");
  function report(text:string, level:Tone="info"){setMessage(text);setTone(level)}
  function fail(reason:unknown){report(providerProblem(reason),"error")}
  const [free,setFree]=useState<string[]>([]);
  const [tested,test]=useState(false);
  const [signing,setSigning]=useState(false);
  const [local,setLocal]=useState<Record<string,Model[]>>({});
  const [scanning,setScanning]=useState(false);
  const [models,setModels]=useState<Model[]>([]);
  const [finding,setFinding]=useState(false);
  const [catalogError,setCatalogError]=useState("");
  const [filter,setFilter]=useState("");
  const attempt=useRef(0);
  const initial=useRef<number|null>(null);
  const kind=draft?vendor(draft.modelSpec):"";
  const ref=draft && reference(draft.apiKey)?draft.apiKey:"";
  const [installed,detect]=useState<string[]>([]);
  const bridge=kind==="swooplet"||kind==="codex"||kind==="acp";
  const isChat=kind==="chatgpt";
  const localChoice=choices.find(c=>c[0]===kind);
  const detected=(kind==="ollama"||kind==="lmstudio") && draft?.baseUrl===localChoice?.[3] ? local[kind] : undefined;

  async function scan(){
    if(!isTauriRuntime()) return;
    setScanning(true);
    void api.installedAgents().then(detect).catch(()=>detect([]));
    const found=await Promise.all(["ollama","lmstudio"].map(async id=>{
      try {return [id,await api.providerCatalog(id)] as const}
      catch {return [id,[]] as const}
    }));
    setLocal(Object.fromEntries(found) as Record<string,Model[]>);
    setScanning(false);
  }
  useEffect(()=>{
    const timer=setTimeout(scan,100);
    return ()=>{
      clearTimeout(timer);
      attempt.current++;
      if(initial.current!==null) void api.cancelSignIn().catch(()=>{});
    };
  },[]);
  const [refresh,reload]=useState(0);
  useEffect(()=>{
    setModels([]);setFilter("");setCatalogError("");setFinding(false);
    if (!isChat||!ref||!isTauriRuntime()) return;
    let active=true;
    setFinding(true);
    api.providerCatalog("chatgpt",ref).then(items=>{
      if(!active)return;
      setModels(items);
      if(!items.length)setCatalogError("No eligible models were returned. Check plan access.");
    }).catch(err=>{if(active)setCatalogError(providerProblem(err))}).finally(()=>{if(active)setFinding(false)});
    return ()=>{active=false};
  },[ref,isChat,refresh,draft?.id,kind]);
  const [link,setLink]=useState("");
  async function connect(manual=false){
    if(initial.current!==null)return;
    setLink("");
    if(!draft || !isTauriRuntime()){report("Open the Windows app to sign in. This preview does not connect accounts.");return;}
    if(!draft.name.trim()||rows.some(a=>a.id!==draft.id&&a.name.trim().toLowerCase()===draft.name.trim().toLowerCase())){
      report("Enter a unique account name first.","error");return;
    }
    const n=++attempt.current;
    initial.current=n;setSigning(true);report("");test(false);
    try{
      const handle=await api.signIn(kind,ref||undefined,manual,url=>{
        if(initial.current===n)setLink(url);
      });
      if(n!==attempt.current)return;
      const linked={...draft,apiKey:handle};
      edit(linked);
      const next=[...rows.filter(a=>a.id!==linked.id),linked];
      setList({rows:next,active});
      localStorage.setItem(key,JSON.stringify({rows:next.map(clean),active}));
      reload(v=>v+1);
      report(isChat?"Signed in. Choose a model.":"OpenRouter connected. Save to use this account.","success");
    }catch(e){if(n===attempt.current)fail(e)}
    finally{if(n===attempt.current){initial.current=null;setLink("");setSigning(false)}}
  }
  async function cancel(){
    ++attempt.current;initial.current=null;setLink("");
    try{await api.cancelSignIn();report("Sign-in cancelled.")}catch(err){fail(err)}
    finally{setSigning(false)}
  }
  function usage(){if(isTauriRuntime())void api.manageUsage().catch(e=>fail(e))}

  function openChat() {
    open(rows.find(a=>vendor(a.modelSpec)==="chatgpt") ?? {
      id:crypto.randomUUID(), name:"ChatGPT", modelSpec:"chatgpt:", apiKey:"", baseUrl:""
    });
  }
  function open(a:Account|null) { edit(a); report(""); test(false); }
  function change(patch:Partial<Account>) {
    if (!draft) return;
    open({...draft,...patch,...(patch.baseUrl!==undefined && patch.baseUrl!==draft.baseUrl ? {apiKey:""} : {})});
  }
  async function commit(next:Account[], selection:Account) {
    if (pending || busy || signing) return;
    wait(true);
    try {
      const {modelSpec,baseUrl,apiKey}=selection;
      if (selection.id!==active || selection===draft || selection.id===demo.id)
        await apply({modelSpec,baseUrl,apiKey});
      const removed=rows.filter(a=>reference(a.apiKey)&&!next.some(b=>b.apiKey===a.apiKey));
      session.clear();
      next.forEach(a=>{if(a.apiKey) session.set(fingerprint(a),a.apiKey)});
      setList({rows:next,active:selection.id});
      open(null);
      localStorage.setItem(key,JSON.stringify({rows:next.map(clean),active:selection.id}));
      for(const a of removed) await api.forgetSignIn(a.apiKey);
    } catch(e) { fail(e); } finally { wait(false); }
  }
  const selected=rows.find(a=>a.id===active) ?? demo;
  function choose(a:Account) {
    if (a.id!==demo.id && validateAccount(a)) { open(a); return; }
    void commit(rows,a);
  }
  async function check() {
    if(!draft) return;
    const error=validateAccount(draft);
    if(error){report(error,"error");return;}
    wait(true);test(false);report("Checking connection…");
    try {
      const {modelSpec,baseUrl,apiKey}=draft;
      await api.agentTestProvider({modelSpec,baseUrl,apiKey});
      report(isTauriRuntime()?"Connected successfully":"Browser preview only. Use the Windows app to test the connection.",isTauriRuntime()?"success":"info");
      test(isTauriRuntime());
    } catch(e){fail(e);test(false)} finally{wait(false)}
  }
  useEffect(()=>{
    if(kind!=="codex" || !isTauriRuntime() || !installed.includes("codex")) return;
    let active=true;
    const refresh=async()=>{
      try {
        await api.agentTestProvider({modelSpec:"codex:codex",baseUrl:"",apiKey:""});
        if(active){report("Connected successfully","success");test(true)}
      } catch(e){if(active){test(false);fail(e)}}
    };
    void refresh();
    window.addEventListener("focus",refresh);
    return ()=>{active=false;window.removeEventListener("focus",refresh)};
  },[kind,installed]);

  async function quickOpenCode(){
    if(busy||pending||!isTauriRuntime())return;
    wait(true);report("Looking for free models…");
    try{
      const [id]=await api.openCodeModels();
      if(!id)throw Error("No free model available. Choose another provider.");
      const account={id:crypto.randomUUID(),name:"OpenCode",modelSpec:"opencode:"+id,apiKey:"",baseUrl:""};
      if(validateAccount(account))throw Error("Unexpected model ID. Choose a free model manually.");
      report("Testing "+id+"…");
      await api.agentTestProvider({modelSpec:account.modelSpec,apiKey:"",baseUrl:""});
      await commit([...rows,account],account);
    }catch(e){fail(e)}
    finally{wait(false)}
  }
  const matches=(...s:string[])=>s.join(" ").toLowerCase().includes(query.trim().toLowerCase());
  const filtered=rows.filter(a=>matches(a.name,a.modelSpec,providerName(a.modelSpec)));
  const available=choices.filter(c=>(c[0]!=="codex" || installed.includes("codex")) && matches(...c));
  return <section className="providerPage">

    <div className="pLine"><div><h1>Providers</h1><p>Choose the AI for voice and typed tasks.</p></div>
      <button className="osAction" disabled={busy||pending} onClick={()=>open({id:crypto.randomUUID(),name:"",modelSpec:"openai-compatible:",baseUrl:"",apiKey:""})}><Plus size={15}/> Add provider</button>
    </div>
    <div className="authCard">
      <strong>Connect your AI</strong>
      <p>Sign in with ChatGPT or use a Google AI Studio API key. Gemini API usage is billed separately from a Google AI subscription.</p>
      <div className="pLine flex-wrap">
        <button className="osAction" disabled={busy||pending} onClick={openChat}>
          <AiLogo spec="chatgpt:" size={16}/> Sign in with ChatGPT
        </button>
        <button className="osAction" disabled={busy||pending} onClick={()=>open(rows.find(a=>vendor(a.modelSpec)==="gemini")??{
          id:crypto.randomUUID(),name:"Gemini",modelSpec:"gemini:gemini-2.5-flash",apiKey:"",baseUrl:""
        })}><AiLogo spec="gemini:" size={16}/> Connect Gemini</button>
        <button className="osAction" disabled={busy||pending} onClick={()=>open(rows.find(a=>a.modelSpec.split("/")[0]==="acp:antigravity")??{
          id:crypto.randomUUID(),name:"Antigravity",modelSpec:"acp:antigravity",apiKey:"",baseUrl:""
        })}><AiLogo spec="acp:antigravity" size={16}/> Connect Antigravity</button>
        {installed.filter(id=>id!=="antigravity"&&Object.hasOwn(agents,id)).map(id=>{
          const name=agents[id as keyof typeof agents]
          return <button key={id} className="osLink" disabled={busy||pending}
            onClick={()=>open({id:crypto.randomUUID(),name:name+" ACP",modelSpec:"acp:"+id,apiKey:"",baseUrl:""})}>
            Connect {name}
          </button>
        })}
      </div>
    </div>
    {rows.length>0 && <div className="pBox pLine pDefault">
      <div><strong>Default provider</strong><p>Used for typed and voice tasks. Tasks run in Do it for me and ask before anything risky.</p></div>
      <select aria-label="Default provider" disabled={busy||pending} value={active} onChange={e=>choose(rows.find(a=>a.id===e.target.value)??demo)}>
        {[demo,...rows].map(a=><option value={a.id} key={a.id}>{a.name}</option>)}
      </select>
    </div>}
    {vendor(selected.modelSpec)==="chatgpt" && <div className="planNote">Using ChatGPT plan · {model(selected.modelSpec)} <button onClick={usage}>Manage usage ↗</button></div>}
    {installed.includes("opencode") && !draft && !rows.some(a=>vendor(a.modelSpec)==="opencode"||a.name.trim().toLowerCase()==="opencode") &&
      <div className="authCard">
        <strong>Try a free text model</strong>
        <p>Requires the native OpenCode CLI. Tests the first available free model and sets it as your default. Tasks and visible control labels go to the remote model.</p>
        <button className="osLink" disabled={busy||pending||signing} onClick={quickOpenCode}>Set up OpenCode Free</button>
      </div>}
    {message&&!draft&&<Feedback text={message} tone={tone}/>}
    {onboarding && <button className="finish" onClick={done}>Continue with {selected.name} <ArrowRight size={15}/></button>}
    {compact && !more ? <button type="button" className="osLink moreProviders" onClick={()=>showMore(true)}>
      More providers <span>Claude, OpenAI, OpenRouter, Ollama, LM Studio and custom servers</span><ChevronRight size={16}/>
    </button> : <>
    <div className="pLine listTitle"><h2>{rows.length?"Saved accounts":"Choose a provider"}</h2><label className="pSearch"><Search size={16}/><input type="search" aria-label="Search providers" placeholder="Search providers" value={query} onChange={e=>search(e.target.value)}/></label></div>
    {rows.length>0 && <div className="pBox">
      {!filtered.length && <p className="pEmpty">{rows.length?"No matching accounts.":"Choose a provider below to add your first account."}</p>}
      {filtered.map(a=><button key={a.id} className="pRow" disabled={pending} onClick={()=>open(a)}>
        <AiLogo spec={a.modelSpec} size={20}/><span><strong>{a.name}</strong><p>{providerName(a.modelSpec)} · {model(a.modelSpec)}</p></span>
        <small>{active===a.id?"Default":validateAccount(a)?"Setup needed":"Saved"}</small><ChevronRight size={16}/>
      </button>)}
    </div>}
    <div className="pLine listTitle">{rows.length>0&&<h2>Add an account</h2>}{isTauriRuntime()&&<button className="osLink" disabled={scanning} onClick={scan}>{scanning?"Checking this PC…":"Refresh local models"}</button>}</div>
    <div className="pBox">
      {available.map(([id,name,hint,url,spec])=>{

        const Icon = ({swooplet:Monitor,"openai-compatible":Plus} as Partial<Record<typeof id,typeof Plus>>)[id];
        return <button key={id} className="pRow" disabled={pending} onClick={()=>open({id:crypto.randomUUID(),name:id==="chatgpt"&&rows.some(a=>a.name===name)?"":name,baseUrl:url,modelSpec:id+":"+spec,apiKey:""})}>
          {Icon?<Icon size={20} strokeWidth={1.65}/>:<AiLogo spec={id+":"} size={20}/>}
          <span><strong>{name}</strong><p>{id==="codex"&&installed.includes("codex")?"Codex detected · check sign-in":id==="acp"&&installed.some(a=>Object.hasOwn(agents,a))?"Detected · "+installed.filter(a=>Object.hasOwn(agents,a)).join(", "):local[id]?.length ? local[id].length + " models detected on this PC" : hint}</p></span><ChevronRight size={16}/>
        </button>
      })}
      {!available.length && <p className="pEmpty">No matches. Use Add provider to configure a custom server.</p>}
    </div>
    </>}

    {draft && <dialog className="providerDialog" aria-label="Provider account" ref={el=>{if(el&&!el.open)el.showModal?.()}} onCancel={e=>{e.preventDefault();if(!pending&&!signing)open(null)}}>
      <div className="pLine"><h2>{providerName(draft.modelSpec)}</h2><button aria-label="Close" disabled={pending||signing} onClick={()=>open(null)}><X size={18}/></button></div>
      {bridge?<div className="authCard">
        {kind==="swooplet"?<>
          <strong>Swooplet Omni 2B</strong>
          <p>Use short English commands like “Click Search”. Only the task and control labels go to your local server. Speech uses your existing recognizer.</p>
          <p>Install llama.cpp and run this command in a terminal. The first start downloads about 1.4 GB under the LFM Open License. Keep the terminal open.</p>
          <code className="block select-text break-all">llama-server -hf kareemgameel/Swooplet-Omni-2B:Q4_K_M --alias swooplet --host 127.0.0.1 --port 8091 -c 4096 -np 1</code>
          <p>Test the connection, then start with Show me first. Choose another provider for longer tasks.</p>
        </>:kind==="codex"?<>
          <strong>Codex CLI</strong>
          {!installed.includes("codex") ? <>
            <p>Codex wasn’t detected. You can connect ChatGPT directly without installing it.</p>
            <button className="osAction" disabled={pending||busy} onClick={openChat}>Sign in with ChatGPT</button>
          </> : <>
          <p>We check your ChatGPT sign-in when you return from the browser. Use Test connection to retry. Screenshots go to Codex when you run a task. Codex plan limits apply.</p>
          <button className="osLink" disabled={pending||busy} onClick={async()=>{
            test(false);
            try{await api.codexLogin();report("Finish ChatGPT sign-in in the browser and test again.")}
            catch(e){fail(e)}
          }}>Sign in through Codex ↗</button></>}
        </>:<>
          <label>Installed agent<select disabled={busy} value={model(draft.modelSpec).split("/")[0]} onChange={e=>{setModels([]);change({modelSpec:"acp:"+e.target.value,name:agents[e.target.value as keyof typeof agents]+" ACP"})}}>
            {Object.entries(agents).map(([id,name])=><option key={id} value={id}>{name}{installed.includes(id)?" · detected":""}</option>)}
          </select></label>
          {model(draft.modelSpec).split("/")[0]==="antigravity"&&<>
            <p>{installed.includes("antigravity")?"Antigravity detected.":"Install the Antigravity CLI and restart OpenSkydive."} Sign in through agy. Your CLI must support agy acp. Available Gemini models depend on your account.</p>
            <button type="button" className="osLink" disabled={busy||pending} onClick={async()=>{
              wait(true);test(false);setModels([]);
              try{await api.antigravityLogin();report("Finish sign-in in your browser, then choose Find Antigravity models.")}
              catch(e){fail(e)}finally{wait(false)}
            }}>Sign in with personal Google account ↗</button>
            <button type="button" className="osAction" disabled={busy||pending} onClick={async()=>{
              wait(true);test(false);report("Reading models from Antigravity…");
              try {
                const items=await api.providerCatalog("antigravity");
                setModels(items);
                report(items.length?"Choose a model and test the connection.":"The agent did not list models. Use its default or connect Gemini with an AI Studio key.");
              }catch(e){setModels([]);fail(e)}finally{wait(false)}
            }}>Find Antigravity models</button>
            <label>Antigravity model<select disabled={busy||pending} value={model(draft.modelSpec).slice(12)} onChange={e=>change({modelSpec:"acp:antigravity"+(e.target.value?"/"+e.target.value:"")})}>
              <option value="">Agent default</option>
              {model(draft.modelSpec).includes("/")&&!models.some(m=>m.id===model(draft.modelSpec).slice(12))&&<option value={model(draft.modelSpec).slice(12)}>{model(draft.modelSpec).slice(12)} · saved</option>}
              {models.map(m=><option key={m.id} value={m.id}>{m.label}</option>)}
            </select></label>
          </>}
          {draft.modelSpec==="acp:custom"&&<p>Set OPENSKYDIVE_ACP_EXE to the full path of a trusted Windows executable that supports the acp subcommand. Restart the app after changing it.</p>}
          {draft.modelSpec==="acp:cursor"&&<p>Testing may open Cursor sign-in if requested by your CLI.</p>}
          <p>Experimental. Sign in with your native CLI first. Testing opens an ACP session. Tasks send text and visible control labels to the selected agent. Its billing and permissions apply. Use a trusted agent configured with tools disabled.</p>
        </>}
      </div>:kind==="claude-cli" ? <div className="authCard">
        <strong>Interactive terminal</strong>
        <p>Install the native claude.exe on PATH. Sign in inside Claude Code to use it directly. This opens a separate terminal and does not connect your subscription to desktop automation.</p>
        <button className="osLink" disabled={busy||pending} onClick={async()=>{
          try {await api.openClaudeTerminal();report("Terminal launched. Sign in there if prompted.")}
          catch(e){fail(e)}
        }}>Open Claude Code ↗</button>
        <strong>Automated desktop tasks</strong>
        <p>Set ANTHROPIC_API_KEY in your Windows user environment, then restart OpenSkydive. Testing and tasks incur API usage. The planner receives task text and accessibility labels without screenshots. For vision, choose Claude in Providers.</p>
      </div> : kind==="opencode" ? <p>Install the native OpenCode CLI on PATH and restart this app. No login or key required. Tasks and accessibility text go to a remote model without screenshots. Free limits apply.</p> : isChat ? null : <p>Choose a vision model. Cloud providers receive screenshots and window controls during tasks, even in Show me first.</p>}
      {(isChat||kind==="openrouter")&&<div className="authCard">
        <strong>{signing?"Connecting…":ref?"Signed in":isChat?"Connect your account":"Connect OpenRouter"}</strong>
        <p>{signing?"Finish in your browser within 3 minutes. If it doesn’t open, cancel and choose manual browser sign-in.":isChat?"Approve access in your browser, then choose a model here. No CLI or API key needed. Plan limits apply. Tasks can send screenshots to ChatGPT.":"Authorize in your browser or enter your own OpenRouter key below."}</p>
        <div className="pLine">
          {signing?<button className="osLink" onClick={cancel}>Cancel sign-in</button>:
            <button className="osAction" disabled={pending||busy} onClick={()=>connect()}>{ref?"Reconnect":isChat?"Continue with ChatGPT":"Continue with OpenRouter"}</button>}
          {!signing&&<button className="osLink" disabled={pending||busy} onClick={()=>connect(true)}>Manual browser sign-in</button>}
          {link&&<div className="w-full min-w-0">
            <p>Copy this private link into your browser on this PC. Do not share it. Return here after approval.</p>
            <input aria-label="Private sign-in link" readOnly value={link} onFocus={e=>e.target.select()}/>
            <button className="osLink" onClick={async()=>{
              try{await navigator.clipboard.writeText(link);report("Link copied. Paste it in your browser.")}
              catch{report("Select the link and press Ctrl+C.")}
            }}>Copy sign-in link</button>
          </div>}
          {isChat&&ref&&<button className="osLink" onClick={usage}>Manage usage ↗</button>}
        </div>
        {isChat&&!ref&&!signing&&<button className="apiAlternative" onClick={()=>open({...draft,modelSpec:"openai:gpt-4o",name:"OpenAI API",apiKey:"",baseUrl:"https://api.openai.com/v1"})}>Use an OpenAI API key instead · billed separately</button>}
      </div>}
      {message&&!(isChat&&catalogError&&tone==="success")&&<Feedback text={message} tone={tone}/>}
      <fieldset hidden={isChat&&!ref&&!!draft.name&& !rows.some(a=>a.id!==draft.id&&a.name.trim().toLowerCase()===draft.name.trim().toLowerCase())} disabled={pending||busy||signing}>
        <label>Account name<input maxLength={60} value={draft.name} onChange={e=>change({name:e.target.value})}/></label>
        {!bridge&&!isChat&&kind!=="opencode"&&kind!=="claude-cli"&&(!fixed(vendor(draft.modelSpec))||vendor(draft.modelSpec)==="openai") && <label>Server URL<input placeholder="https://example.com/v1" value={draft.baseUrl} onChange={e=>change({baseUrl:e.target.value.trim()})}/></label>}
        {bridge?null:kind==="claude-cli" ? <label>Claude model
          <select value={model(draft.modelSpec)} onChange={e=>change({modelSpec:"claude-cli:"+e.target.value})}>
            <option value="haiku">Haiku</option><option value="sonnet">Sonnet</option><option value="opus">Opus</option>
          </select>
        </label> : kind==="opencode" ? <>
          <button className="osLink" onClick={async()=>{
            wait(true); test(false); report("Looking for free models…");
            try {
              const ids=await api.openCodeModels();
              setFree(ids);
              change({modelSpec:"opencode:"+(ids.includes(model(draft.modelSpec))?model(draft.modelSpec):ids[0] || "")});
            } catch(e){setFree([]); fail(e);} finally {wait(false)}
          }}>{free.length?"Refresh free models":"Connect OpenCode"}</button>
          <label>Free model<select value={model(draft.modelSpec)} onChange={e=>change({modelSpec:"opencode:"+e.target.value})}>
            {!free.includes(model(draft.modelSpec))&&<option value={model(draft.modelSpec)}>{model(draft.modelSpec)||"Connect to discover models"}</option>}
            {free.map(id=><option key={id} value={id}>{id}</option>)}
          </select></label>
          <p>Test the connection before saving.</p>
        </> : isChat ? ref && <>
          <div className="pLine modelLine"><strong>Models</strong><button className="osLink" disabled={finding} onClick={()=>reload(n=>n+1)}>Refresh</button></div>
          {finding&&<p>Loading models…</p>}
          {catalogError&&<Feedback tone="error" text={catalogError}/>}
          {models.length>0&&<>
            <input aria-label="Search models" type="search" placeholder="Search models" value={filter} onChange={e=>setFilter(e.target.value)}/>
            <div className="modelChoice">{models.filter(m=>(m.label+" "+m.id).toLowerCase().includes(filter.toLowerCase())).map(m=>
              <button key={m.id} aria-pressed={model(draft.modelSpec)===m.id} onClick={()=>change({modelSpec:"chatgpt:"+m.id})}>{m.label}{model(draft.modelSpec)===m.id&&<Check size={15}/>}</button>)}</div>
          </>}
        </> : <>
          {detected && detected.length>0 && <label>Detected on this PC<select value={model(draft.modelSpec)} onChange={e=>change({modelSpec:kind+":"+e.target.value})}>
            <option value="">Choose a local model</option>
            {detected.map(m=><option key={m.id} value={m.id}>{m.label}</option>)}
          </select></label>}
          <label>Vision model ID<input placeholder="Exact model ID from your provider" value={model(draft.modelSpec)} onChange={e=>change({modelSpec:kind+":"+e.target.value.trim()})}/></label>
          {!ref&&<label>API key {fixed(kind)?"":"(optional)"}<input type="password" autoComplete="off" value={draft.apiKey} onChange={e=>{setModels([]);change({apiKey:e.target.value.trim()})}}/></label>}
          {kind==="gemini"&&<>
            <p className="text-xs text-muted">Use a Google AI Studio API key. Flash models (like gemini-2.5-flash) give the fastest desktop responses. API usage is billed separately from consumer Google AI plans.</p>
            <div className="pLine flex-wrap">
              <button type="button" className="osLink" onClick={()=>api.geminiKeyPage().catch(fail)}>Get a Google AI Studio key ↗</button>
              <button type="button" className="osAction" disabled={!draft.apiKey.trim()} onClick={async()=>{
                wait(true);report("Finding Gemini models…");setModels([]);
                try {
                  const choices=await api.providerCatalog("gemini",draft.apiKey.trim());
                  setModels(choices);
                  report(choices.length?"Choose a model that supports images (Flash recommended).":"No compatible models found. Check your key and model access.");
                }catch(e){fail(e)}finally{wait(false)}
              }}>Find Gemini models</button>
            </div>
            {models.length>0&&<label>Available Gemini models<select value={models.some(m=>m.id===model(draft.modelSpec))?model(draft.modelSpec):""}
              onChange={e=>change({modelSpec:"gemini:"+e.target.value})}>
              <option disabled value="">Choose a model</option>
              {models.map(m=><option key={m.id} value={m.id}>{m.label} · {m.id}</option>)}
            </select></label>}
          </>}
          {!ref&&<p><KeyRound size={13}/> Manual keys are encrypted using Windows Credential Manager. Changing the server clears it.</p>}
          {!fixed(kind)&&<p>Choose a model that accepts images and streams Chat Completions. Model discovery alone can't verify vision support.</p>}
        </>}
        {ref&&<p>Credentials are encrypted on this PC. Removing the account deletes local credentials. Revoke remote access in your provider settings.</p>}

        <div className="pLine">
          <button className="osLink" onClick={check}>{tested?<Check size={14}/>:null}{kind==="claude-cli"?"Test connection · API billing":"Test connection"}</button>
          <button className="osAction" disabled={((bridge||kind==="opencode"||kind==="claude-cli")&&!tested)||isChat&&(!ref||!models.some(m=>m.id===model(draft.modelSpec)))} onClick={()=>{
            const error=validateAccount(draft);
            if(error){report(error,"error");return;}
            if(rows.some(a=>a.id!==draft.id && a.name.trim().toLowerCase()===draft.name.trim().toLowerCase())){report("Choose a unique account name.","error");return;}
            void commit([...rows.filter(a=>a.id!==draft.id),draft],draft);
          }}>Save as default</button>
        </div>
        {rows.some(a=>a.id===draft.id)&&<button className="remove" onClick={()=>{
          if(window.confirm("Remove this saved account? Removing the default switches to the offline demo.")) void commit(rows.filter(a=>a.id!==draft.id),active===draft.id?demo:selected);
        }}><Unplug size={14}/> Remove account</button>}
      </fieldset>
      {busy&&<p>Finish the current run to edit providers.</p>}
    </dialog>}
  </section>
}
