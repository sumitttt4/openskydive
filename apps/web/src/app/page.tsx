"use client";

import { useState } from "react";
import { AudioLines, Download, MousePointer2, Check, ShieldCheck, ScanEye, Mic, Cpu } from "lucide-react";

import {useRelease} from "./Site";
import {FAQ, Reading} from "./Resources";
const repo="https://github.com/sumitttt4/openskydive";
const examples = [
  { name: "Email", task: "Tell Maya the Windows build is ready to test.",
    app: "Mail", title: "Launch update", detail: "To   •   Maya",
    body: "Hi Maya, the Windows build is ready for testing. Can you try it today?",
    action: "Send", status: "Waiting for your approval" },
  { name: "Browser", task: "Find the latest OpenSkydive release.",
    app: "Edge", title: "OpenSkydive releases", detail: "openskydive.live/download",
    body: "Check whether a verified Windows installer is available.",
    action: "Downloads", status: "Previewing the next click" },
  { name: "Notes", task: "Make a checklist for the Windows launch.",
    app: "Notepad", title: "Launch checklist", detail: "launch.txt",
    body: "1. Test the installer\n2. Record a voice demo\n3. Publish the release notes",
    action: "File", status: "Previewing the File menu" },
];

export default function Home() {
  const [index, select] = useState(0);
  const example = examples[index];
  const {beta,installer,exe,releaseName,loaded,available}=useRelease();
  const directReady = loaded && available && !!exe;
  return (
    <>
      <section className="hero">
        <div className="intro">
          <small><i/>Open source for Windows</small>
          <h1>Your desktop.<br/><em>Your model.</em></h1>
          <p>Speak or type a Windows task. Preview the clicks, ask for a hint, or let OpenSkydive work in a window you choose.</p>
          <div className="links">
            <a className="primary" href={directReady ? installer : "/download"} download={directReady ? (exe?.name || true) : undefined}><Download size={18}/>{directReady ? (beta ? "Download unsigned beta" : "Download for Windows") : "Check Windows availability"}</a>
            <a href="/workflows">Explore tasks →</a>
          </div>
          <div className="releaseNote">{beta ? "For isolated testing only · Respect Windows warnings · " : ""}{releaseName ? `${releaseName} · Direct download` : "Windows x64 · Open source · Apache 2.0"}</div>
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
          <article><Mic/><h3>Give it a task</h3><p>Type a request or hold <kbd>Alt + Space</kbd> to speak. In the development build, choose Target App → Live to talk hands-free with a floating companion.</p></article>
          <article><ScanEye/><h3>Preview the steps</h3><p>The agent reads screenshots and Windows controls. Dry-Run shows proposed actions without moving your mouse or typing.</p></article>
          <article><ShieldCheck/><h3>Take control</h3><p>Drive can click and type. Some sensitive actions prompt for approval. Press <kbd>Esc</kbd> twice quickly to stop a run.</p></article>
        </div>
      </section>
      <section className="previewNews">
        <div><small>Windows · 0.3 testing preview</small>
          <h2>“Hey Skydive, remind me in five minutes to stretch.”</h2>
          <p>Draft tasks by voice, set local reminders and review up to three AI plans side by side. Add Windows Hello when approving flagged actions.</p>
        </div>
        <a href="/windows-03">Explore the preview →</a>
      </section>
      <section id="install">
        <div><small>Getting started</small><h2>Try the offline demo.</h2>
          <div className="links">
            <a className="primary" href={directReady ? installer : "/download"} download={directReady ? (exe?.name || true) : undefined}><Download size={17}/>{directReady ? (beta ? "Download unsigned beta" : "Download for Windows") : "Check Windows availability"}</a>
            <a href="/download">All download options →</a>
          </div>
          <div className="releaseNote">{beta ? "For isolated testing only · Respect Windows warnings · " : ""}{releaseName ? `${releaseName} · Windows 10/11 (x64)` : "Windows x64 · Check release status"} · <a href={repo + "#local-development-on-windows"}>Build from source ↗</a></div>
        </div>
        <div className="options">
          <article><Check/><h3>Start with the scripted demo</h3><p>Open Mission Control, choose <code>demo:scripted</code> and run a task in Dry-Run. You’ll see a sample click without giving the app control.</p></article>
          <article><Cpu/><h3>Check your microphone and model</h3><p>In the Windows beta, open Diagnostics to test your mic and install speech recognition. Connect a provider, choose Speak, then stop and review your words before you run the task.</p></article>
        </div>
      </section>
      <section className="providerStrip"><small><i/>Model providers</small><h2>Choose where your screen goes.</h2>
        <p>Run a vision model on your PC with Ollama or LM Studio. The Windows beta also supports ChatGPT through Codex. Hosted vision models can receive screenshots even in Dry-Run. Plan limits and fees may apply.</p>
        <div className="links"><a href="/providers#codex">ChatGPT via Codex</a><a href="/providers#local">Ollama · LM Studio</a><a href="/providers#cloud">OpenAI · Gemini · Claude</a><a href="/providers">All providers →</a></div>
      </section>
      <Reading/>
      <FAQ/>
    </>
  );
}
