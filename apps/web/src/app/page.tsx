"use client";

import { useState } from "react";
import { AudioLines, Download, MousePointer2, Check, ShieldCheck, ScanEye, Mic, Cpu } from "lucide-react";

import {CommandInstall, useRelease} from "./Site";
import {FAQ, Reading} from "./Resources";
const repo="https://github.com/sumitttt4/openskydive";
const examples = [
  { name: "Email", task: "Tell Maya the Windows build is ready to test.",
    app: "Mail", title: "Launch update", detail: "To   •   Maya",
    body: "Hi Maya, the Windows build is ready for testing. Can you try it today?",
    action: "Send", status: "Waiting for your approval before sending" },
  { name: "Browser", task: "Open Chrome and search for the best laptops under ₹60,000.",
    app: "Chrome", title: "Google Search", detail: "google.com/search?q=best+laptops+under+60000",
    body: "Opened locally without extra model turns, then verified the destination.",
    action: "Results", status: "Destination verified in Chrome" },
  { name: "Notes", task: "Open Notepad and draft a checklist for the Windows launch.",
    app: "Notepad", title: "Launch checklist", detail: "launch.txt",
    body: "1. Test the installer\n2. Record a voice demo\n3. Publish the release notes",
    action: "File", status: "Previewing the File menu" },
  { name: "Interrupt", task: "Stop task. Instead, switch to the next tab.",
    app: "Edge", title: "Mid-task redirect", detail: "Esc x2 or voice interrupt",
    body: "Pending actions are cancelled immediately and held keys are released safely.",
    action: "Next tab", status: "Interrupted cleanly and switched tab" },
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
          <small><i/>Open source for Windows 10 &amp; 11</small>
          <h1>Your Windows PC.<br/><em>Your AI. Your voice.</em></h1>
          <p>Speak or type a Windows task. Local commands like opening apps and navigating sites run right away; multi-step tasks use your chosen AI with preview, window isolation, and instant stop.</p>
          <div className="links">
            <a className="primary" href={directReady ? installer : "/download"} download={directReady ? (exe?.name || true) : undefined}><Download size={18}/>{directReady ? (beta ? "Download unsigned beta" : "Download for Windows") : "Check Windows availability"}</a>
            <a href="/workflows">Explore tasks →</a>
          </div>
          <div className="releaseNote">{beta ? "For isolated testing only · Respect Windows warnings · " : ""}{releaseName ? `${releaseName} · Direct download` : "Windows x64 · Open source · Apache 2.0"}</div>
          <CommandInstall compact />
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
        <h2>Preview, show me, or run.</h2>
        <div className="steps">
          <article><Mic/><h3>Fast local commands</h3><p>Hold <kbd>Alt + Space</kbd> or click Speak. Predictable requests like opening Chrome, visiting GitHub, scrolling, or switching tabs route locally without unnecessary AI round trips.</p></article>
          <article><ScanEye/><h3>Four clear control levels</h3><p>Start in <strong>Preview only</strong> (zero clicks), ask <strong>Show me how</strong> for one guided hint at a time, lock actions to <strong>Control one window</strong>, or enable <strong>Control desktop</strong> when you are ready.</p></article>
          <article><ShieldCheck/><h3>Instant, reliable stop</h3><p>Press <kbd>Esc</kbd> twice anywhere, move your mouse, say &ldquo;stop&rdquo;, or deny any sensitive confirmation prompt. OpenSkydive halts queued actions and releases held keys immediately.</p></article>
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
          <CommandInstall />
        </div>
        <div className="options">
          <article><Check/><h3>Start with the scripted demo</h3><p>Open Mission Control, choose <code>demo:scripted</code> and run a task in Dry-Run. You’ll see a sample click without giving the app control.</p></article>
          <article><Cpu/><h3>Check your microphone and model</h3><p>In the Windows beta, open Diagnostics to test your mic and install speech recognition. Connect a provider, choose Speak, then stop and review your words before you run the task.</p></article>
        </div>
      </section>
      <section className="providerStrip"><small><i/>Model providers</small><h2>Choose where your screen goes.</h2>
        <p>Sign in with ChatGPT, connect Gemini with a Google AI Studio API key, or keep vision completely local with Ollama or LM Studio. Hosted models can receive screenshots even in Preview, and API billing is separate from consumer AI subscriptions.</p>
        <div className="links"><a href="/providers#codex">ChatGPT &amp; Codex</a><a href="/providers#cloud">Gemini · OpenAI · Claude</a><a href="/providers#local">Ollama · LM Studio</a><a href="/providers">All providers →</a></div>
      </section>
      <Reading/>
      <FAQ/>
    </>
  );
}
