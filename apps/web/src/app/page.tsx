"use client";

import { Download, Check, ShieldCheck, ScanEye, Mic, Cpu } from "lucide-react";

import {CommandInstall, useRelease} from "./Site";
import {FAQ, Reading} from "./Resources";
import {DemoPlayer} from "../components/DemoPlayer";
const repo="https://github.com/sumitttt4/openskydive";

export default function Home() {
  const {beta,installer,exe,releaseName,loaded,available,android}=useRelease();
  const directReady = loaded && available && !!exe;
  return (
    <>
      <section className="hero">
        <div className="intro">
          <small><i/>Open source for Windows</small>
          <h1>Your desktop.<br/><em>Your model.</em></h1>
          <p>Speak or type a Windows task. Run simple commands locally, preview every click, or let your AI work in a window you choose.</p>
          <div className="links">
            <a className="primary" href={directReady ? installer : "/download"} download={directReady ? (exe?.name || true) : undefined}><Download size={18}/>{directReady ? (beta ? "Download unsigned beta" : "Download for Windows") : "Check Windows availability"}</a>
            {android && <a className="secondaryBtn" href={android.url} download={android.name}><Download size={17}/>Download for Android</a>}
            <a href="/workflows">Explore tasks →</a>
          </div>
          <CommandInstall compact />
          <div className="releaseNote">{beta ? "For isolated testing only · Respect Windows warnings · " : ""}{releaseName ? `${releaseName} · Direct download` : "Windows x64 · Open source · Apache 2.0"} · <a href="#install">All CLI options ↓</a></div>
        </div>
        <div className="sky" id="demo">
          <DemoPlayer/>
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
        <div><small>Windows · 0.4</small>
          <h2>“Post this on X.” Done, without asking twice.</h2>
          <p>Say the action once and OpenSkydive presses that button. Faster typing, approvals in the pill and free natural voices that run on your PC.</p>
        </div>
        <a href="/windows-04">See what’s new →</a>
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
