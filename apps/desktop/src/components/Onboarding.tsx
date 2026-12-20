import type { ReactNode } from "react";
import { ArrowLeft, ArrowRight, Check, Cpu, Mic, MousePointerClick, Shield } from "./icons";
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

/** First-run setup on one screen: connect an AI, get voice ready, start. */
export function Onboarding(p: Props) {
  const skipLabel = p.onboarded ? "Back to Mission Control" : "Skip to Mission Control";
  const downloading = p.voice.percent !== null;

  if (p.step === 1) {
    return (
      <section className="onboarding" aria-labelledby="obTitle">
        <div className="obTop">
          <button type="button" className="obBack" onClick={() => { p.setConnecting(false); p.go(0); }}>
            <ArrowLeft size={15} /> Back
          </button>
          <span className="obBrand" aria-hidden="true"><img src="/mark.svg" alt="" />OpenSkydive</span>
          <button type="button" className="obSkip" disabled={p.busy} onClick={p.skip}>{skipLabel}</button>
        </div>
        <div className="obBody">
          <h1 id="obTitle">Choose your AI</h1>
          <p className="obLead">OpenSkydive sends your request and screenshots of your screen to the AI you choose. You can change it later in Settings.</p>
          <div className="obProviders">{p.providers}</div>
        </div>
      </section>
    );
  }

  const voiceText = p.speechReady
    ? <>{p.holdToTalk ? "Hold" : "Press"} <Keys shortcut={p.shortcut} /> anywhere in Windows and speak.</>
    : downloading
    ? `Downloading the speech model… ${Math.round(p.voice.percent ?? 0)}%. You can keep going.`
    : p.voice.issue
    ? p.voice.issue
    : p.cloudSpeech
    ? "Uses the transcription service from Voice settings."
    : `One download${p.voice.sizeMb ? ` (${p.voice.sizeMb} MB)` : ""}. Speech is recognised on this PC.`;

  return (
    <section className="onboarding" aria-labelledby="obTitle">
      <div className="obHero">
        <div className="obSunrise" aria-hidden="true"><img src="/mark.svg" alt="" /></div>
        <h1 id="obTitle">Welcome to OpenSkydive</h1>
        <p>Control Windows by voice or text. Two things and you are set.</p>

        <ol className="obChecklist" aria-label="Setup">
          <li data-done={!p.demoMode}>
            <span className="obStatus" aria-hidden="true">{!p.demoMode ? <Check size={16} /> : <Cpu size={16} />}</span>
            <span className="obItem">
              <strong>{p.demoMode ? "Choose your AI" : p.providerLabel + " connected"}</strong>
              <small>{p.demoMode ? "Sign in with ChatGPT, add a Gemini key or use an AI on this PC." : "It sees your screen and does the clicking."}</small>
            </span>
            <button type="button" className={p.demoMode ? "obPrimary obSmall" : "obGhost obSmall"} disabled={p.busy}
              onClick={() => { p.setConnecting(true); p.go(1); }}>
              {p.demoMode ? "Connect" : "Change"}
            </button>
          </li>
          <li data-done={p.speechReady}>
            <span className="obStatus" aria-hidden="true">{p.speechReady ? <Check size={16} /> : <Mic size={16} />}</span>
            <span className="obItem">
              <strong>{p.speechReady ? "Voice is ready" : "Turn on your voice"}</strong>
              <small aria-live="polite">{voiceText}</small>
              {downloading && <span className="obBar" aria-hidden="true"><i style={{ width: `${Math.max(3, p.voice.percent ?? 0)}%` }} /></span>}
            </span>
            {!p.speechReady && !downloading && !p.cloudSpeech && (
              <button type="button" className="obPrimary obSmall" disabled={p.busy} onClick={p.setUpVoice}>
                {p.voice.issue ? "Retry" : "Download"}
              </button>
            )}
          </li>
        </ol>

        <ul className="obRules" aria-label="Staying in control">
          <li><kbd>Esc</kbd><kbd>Esc</kbd><span>Press Esc twice to stop at once.</span></li>
          <li><MousePointerClick size={16} aria-hidden /><span>Move the mouse or type and it pauses.</span></li>
          <li><Shield size={16} aria-hidden /><span>Send, Delete and Pay wait for your OK.</span></li>
        </ul>

        <div className="obActions">
          <button type="button" className="obPrimary" disabled={p.busy} onClick={() => p.finish(p.demoMode ? "dry_run" : "drive")}>
            {p.demoMode ? "Start with the offline demo" : "Start using OpenSkydive"} <ArrowRight size={16} />
          </button>
          {p.demoMode && (
            <button type="button" className="obGhost" disabled={p.busy} onClick={p.loadExample}>Load offline demo</button>
          )}
        </div>
        <p className="obNote">{p.demoMode
          ? "The demo shows where it would click and leaves your PC untouched."
          : "It starts in Do it for me. Pick Show me first from the mode menu any time."}</p>

        <button type="button" className="obSkipLink" disabled={p.busy} onClick={p.skip}>{skipLabel}</button>
        <label className="obStartup">
          <input type="checkbox" checked={p.showOnStartup} onChange={e => p.setShowOnStartup(e.currentTarget.checked)} />
          Show Welcome on startup
        </label>
      </div>
    </section>
  );
}
