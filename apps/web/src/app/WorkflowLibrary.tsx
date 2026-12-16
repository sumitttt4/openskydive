"use client";

import { Search, Plus, Globe, FileText, ScanEye } from "lucide-react";
import { useRef, useState } from "react";

import {catalog,workflowPath} from "./catalog";

export function PromptEditor({title,task,guide=false}:{title:string;task:string;guide?:boolean}){
  const field=useRef<HTMLTextAreaElement>(null);
  const [value,edit]=useState(task);
  const [notice,report]=useState("");
  async function copy(){
    try { await navigator.clipboard.writeText(value.trim()); report("Prompt copied."); }
    catch { field.current?.focus(); field.current?.select(); report("Press Ctrl+C to copy the selected prompt."); }
  }
  return <div className="promptEditor">
    <textarea ref={field} aria-label={title} rows={4} maxLength={2000} value={value}
      onChange={e=>{edit(e.target.value);report("")}}/>
    <div className="links">
      {value===task&&<a className="primary" href={"openskydive://"+workflowPath(title)} onClick={()=>report("If the Windows app didn’t open, copy the prompt and paste it into Mission Control.")}>Try in OpenSkydive ↗</a>}
      <button className={value!==task?"primary":""} disabled={!value.trim()} onClick={copy}>Copy prompt</button>
      {value!==task&&<button onClick={()=>{edit(task);report("")}}>Reset prompt</button>}
      {guide&&<a href={"/"+workflowPath(title)}>View guide →</a>}
    </div>
    {value!==task && <p>Copy your edited prompt into Mission Control. Reset it to open the original task directly.</p>}
    <details><summary>Advanced export</summary>
      {value.trim()&&<a download={workflowPath(title).split("/")[1]+".json"}
        href={"data:application/json;charset=utf-8,"+encodeURIComponent(JSON.stringify([value.trim()]))}>Download JSON ↓</a>}
    </details>
    <span role="status">{notice}</span>
  </div>
}

export function WorkflowLibrary({standalone=false}={}) {
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("All");

  const results = catalog.filter(([group, title, task]) =>
    (category === "All" || group === category) &&
    [title, task, group].join(" ").toLowerCase().includes(search.trim().toLowerCase())
  );
  return (
    <section className="library" id="workflows" aria-labelledby="workflow-title">
      <small>Community library</small>
      {standalone?<h1 id="workflow-title">Workflow library</h1>:<h2 id="workflow-title">Start with a task.</h2>}
      <p>Try in OpenSkydive opens a draft for review in compatible Windows builds. Nothing runs until you start it. For MSI installs, older builds or edited prompts, use Copy prompt.</p>
      <details className="workflowDemo">
        <summary>Advanced · Watch the import demo <Plus className="expand" size={19}/></summary>
        <p>Recorded in the desktop UI preview. Edit the checklist, download its JSON, then import it in Mission Control and add a private note. No desktop actions are executed.</p>
        <video controls playsInline muted preload="none" aria-label="Edit and import a launch checklist, then save a local note" src="/workflow-demo.mp4"/>
      </details>
      <div className="filters">
        <label><Search size={17}/><input aria-label="Search workflows" type="search" placeholder="Search tasks…" value={search} onChange={e => setSearch(e.target.value)} /></label>
        <div role="group" aria-label="Task category">
          {["All", ...new Set(catalog.map(([group]) => group))].map(group =>
            <button key={group} type="button" aria-pressed={category === group} onClick={() => setCategory(group)}>{group}</button>)}
        </div>
        <span role="status">{results.length} {results.length === 1 ? "task" : "tasks"}</span>
      </div>
      {results.map(([group, title, task]) => {

        return (
          <details key={title}>
            <summary><span className="taskIcon">{group === "Notes" ? <FileText size={18}/> : group === "Browser" ? <Globe size={18}/> : <ScanEye size={18}/>}</span>{title}<span className="tag">{group}</span><Plus className="expand" size={19}/></summary>
            <PromptEditor title={title} task={task} guide/>
          </details>
        );
      })}
      {!results.length && <div className="empty">No matching tasks. <button onClick={() => { setSearch(""); setCategory("All"); }}>Clear filters</button></div>}
      <p>Have a useful task? <a href="https://github.com/sumitttt4/openskydive/issues/new?template=workflow.yml">Suggest a workflow on GitHub ↗</a></p>
    </section>
  );
}
