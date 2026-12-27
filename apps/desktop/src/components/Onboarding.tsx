import type { ReactNode } from "react";
import { ArrowLeft, ArrowRight, Check, Cpu, Mic } from "./icons";
import { AiLogo } from "./AiLogo";
import { Parachute } from "./Parachute";
import "./onboarding.css";

/** 0 is the single setup screen; 1 shows the AI picker inline. */
export type OnboardingStep = 0 | 1;
export type FirstMode = "dry_run" | "drive";

export interface VoiceSetup {
  /** 0–100 while the speech model downloads, otherwise null. */
  percent: number | null;
  sizeMb: number | null;
  issue: string | null;
}

interface Props {
  step: OnboardingStep;
  go: (step: OnboardingStep) => void;
  /** True after the user finished or skipped setup once. */
  onboarded: boolean;
  demoMode: boolean;
  providerLabel: string;
  providerSpec: string;
  speechReady: boolean;
  /** True when speech goes to a cloud transcription service instead of this PC. */
  cloudSpeech: boolean;
  shortcut: string;
  holdToTalk: boolean;
  busy: boolean;
  /** The Providers page in onboarding mode, shown inline when choosing the AI. */
  providers: ReactNode;
  connecting: boolean;
  setConnecting: (open: boolean) => void;
  showOnStartup: boolean;
  setShowOnStartup: (show: boolean) => void;
  voice: VoiceSetup;
  setUpVoice: () => void;
  loadExample: () => void;
  skip: () => void;
  finish: (mode: FirstMode) => void;
}

function Keys({ shortcut }: { shortcut: string }) {
  return <span className="obKeys">{shortcut.split("+").map(k => <kbd key={k}>{k.trim()}</kbd>)}</span>;
}

/** The start screen. It asks for an AI and a voice while either is missing, and otherwise only shows how to begin. */
export function Onboarding(p: Props) {
  const skipLabel = p.onboarded ? "Back to Mission Control" : "Skip to Mission Control";
  const downloading = p.voice.percent !== null;
  const voiceReady = p.speechReady || p.cloudSpeech;
  const ready = !p.demoMode && voiceReady;

  if (p.step === 1) {
    return (
      <section className="onboarding obChoose" aria-labelledby="obTitle">
        <header>
          <div className="obTop">
            <button type="button" className="obLink" onClick={() => { p.setConnecting(false); p.go(0); }}>
              <ArrowLeft size={16} /> Back
            </button>
            <button type="button" className="obLink" disabled={p.busy} onClick={p.skip}>{skipLabel}</button>
          </div>
          <div className="obWidth">
            <h1 id="obTitle">Choose your AI</h1>
            <p>It gets your request and pictures of your screen, and decides where to click. You can change it later in Settings.</p>
          </div>
        </header>
        <div className="obProviders obWidth">{p.providers}</div>
      </section>
    );
  }

  const voiceText = p.cloudSpeech
    ? "Uses the transcription service from Voice settings."
    : p.speechReady
    ? "Your speech is turned into text on this PC."
    : downloading
    ? `Downloading… ${Math.round(p.voice.percent ?? 0)}%. You can keep going.`
    : p.voice.issue
    ? p.voice.issue
    : `One download${p.voice.sizeMb ? ` of ${p.voice.sizeMb} MB` : ""}. Your voice stays on this PC.`;

  return (
    <section className="onboarding obSky" aria-labelledby="obTitle">
      <div className="obTop">
        <span className="obBrand"><img src="/mark.svg" alt="" />OpenSkydive</span>
        <button type="button" className="obLink" disabled={p.busy} onClick={p.skip}>{skipLabel}</button>
      </div>

      <div className="obScene">
        <div className="obText">
          <h1 id="obTitle">Let go of<br />the mouse.</h1>
          {ready
            ? <p className="obLead">{p.holdToTalk ? "Hold" : "Press"} <Keys shortcut={p.shortcut} /> in any app and say what you need done.</p>
            : <p className="obLead">{voiceReady || !p.demoMode ? "One quick thing" : "Two quick things"}, then tell Windows what you need done.</p>}

          {!ready && (
            <ol className="obSteps" aria-label="Setup">
              <li data-done={!p.demoMode}>
                <span className="obStatus" aria-hidden="true">{!p.demoMode ? <AiLogo spec={p.providerSpec} size={20} /> : <Cpu size={18} />}</span>
                <span className="obItem">
                  <strong>{p.demoMode ? "Choose your AI" : p.providerLabel + " connected"}</strong>
                  <small>{p.demoMode ? "Sign in with ChatGPT, add a key, or run one on this PC." : "It sees your screen and does the clicking."}</small>
                </span>
                <button type="button" className={p.demoMode ? "obButton obWhite" : "obButton obClear"} disabled={p.busy}
                  onClick={() => { p.setConnecting(true); p.go(1); }}>
                  {p.demoMode ? "Connect" : "Change"}
                </button>
              </li>
              <li data-done={voiceReady}>
                <span className="obStatus" aria-hidden="true">{voiceReady ? <Check size={18} /> : <Mic size={18} />}</span>
                <span className="obItem">
                  <strong>{voiceReady ? "Voice is ready" : "Turn on your voice"}</strong>
                  <small aria-live="polite">{voiceText}</small>
                  {downloading && <span className="obBar" aria-hidden="true"><i style={{ width: `${Math.max(3, p.voice.percent ?? 0)}%` }} /></span>}
                </span>
                {!voiceReady && !downloading && (
                  <button type="button" className="obButton obWhite" disabled={p.busy} onClick={p.setUpVoice}>
                    {p.voice.issue ? "Retry" : "Download"}
                  </button>
                )}
              </li>
            </ol>
          )}

          <div className="obActions">
            <button type="button" className="obButton obStart" disabled={p.busy} onClick={() => p.finish(p.demoMode ? "dry_run" : "drive")}>
              {p.demoMode ? "Start with the offline demo" : "Start using OpenSkydive"} <ArrowRight size={18} />
            </button>
            {p.demoMode && (
              <button type="button" className="obButton obClear" disabled={p.busy} onClick={p.loadExample}>See an example</button>
            )}
            {ready && (
              <button type="button" className="obButton obClear" disabled={p.busy} onClick={() => { p.setConnecting(true); p.go(1); }}>
                Change AI
              </button>
            )}
          </div>
          <p className="obNote">{ready && <AiLogo spec={p.providerSpec} size={16} />}{p.demoMode
            ? "The demo shows where it would click and leaves your PC untouched."
            : `${ready ? `Using ${p.providerLabel}. ` : ""}To see each step before it acts, pick Show me first.`}</p>
        </div>
        <Parachute />
      </div>

      <footer className="obGround">
        <ul aria-label="Staying in control">
          <li>Press <kbd>Esc</kbd> twice to stop.</li>
          <li>Move the mouse to pause.</li>
          <li>Paying and deleting always ask first.</li>
        </ul>
        <label className="obStartup">
          <input type="checkbox" checked={p.showOnStartup} onChange={e => p.setShowOnStartup(e.currentTarget.checked)} />
          Show this when OpenSkydive starts
        </label>
      </footer>
    </section>
  );
}
