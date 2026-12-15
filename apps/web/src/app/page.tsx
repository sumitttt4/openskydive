"use client";

import { WorkflowLibrary } from "./WorkflowLibrary";
import { useEffect, useState } from "react";
import { ArrowUpRight, AudioLines, Github, Download, MousePointer2, Check, ShieldCheck, ScanEye, Mic, Cpu } from "lucide-react";

const repo = "https://github.com/sumitttt4/openskydive";
const examples = [
  { name: "Email", task: "Tell Maya the Windows build is ready to test.",
    app: "Mail", title: "Launch update", detail: "To   •   Maya",
    body: "Hi Maya, the Windows build is ready for testing. Can you try it today?",
    action: "Send", status: "Waiting for your approval" },
  { name: "Browser", task: "Find the latest OpenSkydive release.",
    app: "Edge", title: "OpenSkydive releases", detail: "github.com/sumitttt4/openskydive",
    body: "Open the repository and look for the latest Windows installer under Releases.",
    action: "Releases", status: "Previewing the next click" },
  { name: "Notes", task: "Make a checklist for the Windows launch.",
    app: "Notepad", title: "Launch checklist", detail: "launch.txt",
    body: "1. Test the installer\n2. Record a voice demo\n3. Publish the release notes",
    action: "File", status: "Previewing the File menu" },
];

export default function Home() {
  const [index, select] = useState(0);
  const example = examples[index];
  const [installer, setInstaller] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    fetch("https://api.github.com/repos/sumitttt4/openskydive/releases/latest", { signal: controller.signal })
      .then(response => response.ok ? response.json() : null)
      .then(release => {
        const asset = release?.assets?.find((item: { name: string }) =>
          /x64.*setup\.exe$/i.test(item.name));
        const url = asset?.browser_download_url;
        if (!controller.signal.aborted && typeof url === "string" && url.startsWith(repo + "/releases/download/")) setInstaller(url);
      }).catch(() => { /* Keep the releases link available offline or when rate limited. */ });
    return () => controller.abort();
  }, []);
  return (
    <main id="top">
      <header>
        <a className="brand" href="#top"><span className="mark" />OpenSkydive</a>
        <nav><a href="#demo">Demo</a><a href="#features">How it works</a><a href="#workflows">Workflows</a><a href="#install">Setup</a></nav>
        <a className="source" href={repo}><Github size={17}/>GitHub <ArrowUpRight size={15}/></a>
      </header>
      <section className="hero">
        <div className="intro">
          <small><i/>Open source for Windows</small>
          <h1>Your desktop.<br/><em>Your model.</em></h1>
          <p>OpenSkydive is an open-source Windows assistant. Speak or type a task, preview each click, then let it work. Bring a vision model from OpenRouter, Gemini or OpenAI, or run one locally.</p>
          <div className="links">
            <a className="primary" href={installer || repo + "/releases"}><Download size={18}/>{installer ? "Download Windows x64" : "Windows releases"}</a>
            <a href="#install">Setup guide ↓</a>
          </div>
        </div>
        <div className="sky" id="demo">
          <div className="tabs" role="group" aria-label="Simulated tasks">
            {examples.map((item, i) => (
              <button key={item.name} aria-pressed={i === index} onClick={() => select(i)}>{item.name}</button>
            ))}
          </div>
          <div aria-live="polite" className="stage" key={index}>
            <div className="voice"><AudioLines size={22}/>{example.task}</div>
            <div className="window">
              <div className="bar">{example.app}<span aria-hidden="true">─　 □　 ×</span></div>
              <div className="paper">
                <div className="detail">{example.detail}</div>
                <h3>{example.title}</h3>
                <div className="copy">{example.body}</div>
                <span className="target">{example.action}<MousePointer2 size={27} fill="#ff622b"/></span>
              </div>
            </div>
            <div className="status"><ShieldCheck size={17}/>{example.status}</div>
          </div>
          <small>Interactive simulation</small>
        </div>
      </section>
      <section id="features">
        <small>How it works</small>
        <h2>From a request to a click.</h2>
        <div className="steps">
          <article><Mic/><h3>Give it a task</h3><p>Hold <kbd>Alt + Space</kbd> to speak or type a request. Choose a local speech model to transcribe on your PC.</p></article>
          <article><ScanEye/><h3>Preview the steps</h3><p>The agent reads screenshots and Windows controls. Dry-Run shows proposed actions without moving your mouse or typing.</p></article>
          <article><ShieldCheck/><h3>Take control</h3><p>Drive can click and type. Some sensitive actions prompt for approval. Press <kbd>Esc</kbd> twice quickly to stop a run.</p></article>
        </div>
      </section>
      <section id="install">
        <div><small>Getting started</small><h2>Try it without an API key.</h2>
          <a className="primary" href={repo + "#local-development-on-windows"}>Build from source <ArrowUpRight size={17}/></a>
        </div>
        <div className="options">
          <article><Check/><h3>Start with the scripted demo</h3><p>Check <a href={repo + "/releases"}>GitHub Releases</a> for a Windows installer or build locally. Select <code>demo:scripted</code> and Dry-Run to explore the overlay offline.</p></article>
          <article><Cpu/><h3>Connect a vision model for real tasks</h3><p>Choose Ollama, LM Studio, Claude, or a compatible server that accepts images and streams chat responses. Cloud models receive screen content even in Dry-Run. Provider fees may apply.</p></article>
        </div>
      </section>
      <WorkflowLibrary />
      <footer><a href="#top">OpenSkydive ↑</a><a href={repo + "/blob/main/LICENSE"}>Apache 2.0</a></footer>
    </main>
  );
}
