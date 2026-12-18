import type { ReactNode } from "react";
import { ArrowLeft, ArrowRight, Check, Cpu, Eye, Hand, Keyboard, Mic, MousePointerClick, Shield } from "./icons";
import "./onboarding.css";

export type OnboardingStep = 0 | 1 | 2 | 3;
export type FirstMode = "dry_run" | "drive";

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
  /** The Providers page in onboarding mode, shown inline on the AI step. */
  providers: ReactNode;
  connecting: boolean;
  setConnecting: (open: boolean) => void;
  showOnStartup: boolean;
  setShowOnStartup: (show: boolean) => void;
  setUpVoice: () => void;
  testMicrophone: () => void;
  loadExample: () => void;
  skip: () => void;
  finish: (mode: FirstMode) => void;
  firstMode: FirstMode;
  chooseFirstMode: (mode: FirstMode) => void;
}

const STEPS = ["Your AI", "Voice", "How it works"] as const;

function Keys({ shortcut }: { shortcut: string }) {
  return <span className="obKeys">{shortcut.split("+").map(k => <kbd key={k}>{k.trim()}</kbd>)}</span>;
}

/** First-run setup: welcome, connect an AI, turn on voice, learn the controls. */
export function Onboarding(p: Props) {
  const skipLabel = p.onboarded ? "Back to Mission Control" : "Skip to Mission Control";
  const header = p.step > 0 && (
    <div className="obTop">
      <button type="button" className="obBack" onClick={() => {
        if (p.step === 1 && p.connecting) p.setConnecting(false);
        else p.go((p.step - 1) as OnboardingStep);
      }}>
        <ArrowLeft size={15} /> Back
      </button>
      <span className="obBrand" aria-hidden="true"><img src="/mark.svg" alt="" />OpenSkydive</span>
      <button type="button" className="obSkip" disabled={p.busy} onClick={p.skip}>{skipLabel}</button>
    </div>
  );
  const progress = p.step > 0 && (
    <div className="obProgress" role="group" aria-label={`Step ${p.step} of ${STEPS.length}: ${STEPS[p.step - 1]}`}>
      <ol aria-hidden="true">
        {STEPS.map((label, i) => <li key={label} data-state={i + 1 < p.step ? "done" : i + 1 === p.step ? "current" : "next"} />)}
      </ol>
      <span>Step {p.step} of {STEPS.length}</span>
    </div>
  );

  return (
    <section className="onboarding" aria-labelledby="obTitle">
      {header}

      {p.step === 0 && (
        <div className="obHero">
          <div className="obSunrise" aria-hidden="true"><img src="/mark.svg" alt="" /></div>
          <h1 id="obTitle">Welcome to OpenSkydive</h1>
          <p>Control Windows by voice or text. You decide when it can act.</p>
          <div className="obRows">
            <button type="button" disabled={p.busy} onClick={() => p.go(1)}>
              <Cpu aria-hidden /><span><strong>{p.demoMode ? "Choose your AI" : p.providerLabel + " selected"}</strong>
              <small>{p.demoMode ? "Sign in with ChatGPT, add an API key or use a local model." : "Change the provider for voice and typed tasks."}</small></span>
              <b>{p.demoMode ? "Connect" : "Change"}</b>
            </button>
            <button type="button" disabled={p.busy} onClick={() => p.go(2)}>
              <Mic aria-hidden /><span><strong>{p.speechReady ? "Check your microphone" : "Set up voice"}</strong>
              <small>{p.speechReady ? <>Then {p.holdToTalk ? "hold" : "press"} <Keys shortcut={p.shortcut} /> anywhere and speak.</> : "Optional. Download a speech model or keep typing."}</small></span>
              <b>{p.speechReady ? "Test" : "Set up"}</b>
            </button>
            <button type="button" disabled={p.busy} onClick={() => p.go(3)}>
              <Shield aria-hidden /><span><strong>Review privacy and controls</strong>
              <small>Hosted AI can receive screen images and task text, even in Preview.</small></span>
              <b>Review</b>
            </button>
          </div>
          <div className="obTry">
            <div><strong>{p.demoMode ? "Try it without an account" : "Try a guided task"}</strong>
              <p>{p.demoMode ? "See where OpenSkydive would click. The offline demo leaves your desktop untouched." : "Open Notepad. Load a question, select its window and choose Show me."}</p></div>
            <button type="button" className="obPrimary" disabled={p.busy} onClick={p.loadExample}>
              {p.demoMode ? "Load offline demo" : "Try Guide"}
            </button>
          </div>
          <button type="button" className="obSkipLink" disabled={p.busy} onClick={p.skip}>{skipLabel}</button>
          <label className="obStartup">
            <input type="checkbox" checked={p.showOnStartup} onChange={e => p.setShowOnStartup(e.currentTarget.checked)} />
            Show Welcome on startup
          </label>
        </div>
      )}

      {p.step === 1 && (
        <div className="obBody">
          {progress}
          <h1 id="obTitle">Choose your AI</h1>
          <p className="obLead">OpenSkydive sends your request and screenshots of your screen to the AI you choose. You can change it later in Settings.</p>
          {!p.connecting && (
            <div className="obChoices">
              <button type="button" className="obChoice" data-selected={!p.demoMode} disabled={p.busy} onClick={() => p.setConnecting(true)}>
                <strong>{p.demoMode ? "Connect an AI" : p.providerLabel}</strong>
                <span>{p.demoMode ? "Sign in with ChatGPT, add a Gemini key, or use an AI on this PC." : "Connected. Choose to switch or add another."}</span>
                {!p.demoMode && <Check className="obTick" size={16} aria-hidden />}
              </button>
              <button type="button" className="obChoice" data-selected={p.demoMode} disabled={p.busy} onClick={() => p.go(2)}>
                <strong>Try the offline demo</strong>
                <span>No account needed. It shows what it would click without touching your PC.</span>
                {p.demoMode && <Check className="obTick" size={16} aria-hidden />}
              </button>
            </div>
          )}
          {p.connecting && <div className="obProviders">{p.providers}</div>}
          {!p.connecting && (
            <div className="obActions">
              <button type="button" className="obPrimary" disabled={p.busy} onClick={() => p.go(2)}>
                Continue{p.demoMode ? " with the demo" : ""} <ArrowRight size={16} />
              </button>
            </div>
          )}
        </div>
      )}

      {p.step === 2 && (
        <div className="obBody">
          {progress}
          <h1 id="obTitle">Turn on your voice</h1>
          <p className="obLead">{p.cloudSpeech
            ? "Your speech is sent to the transcription service you set up in Voice settings."
            : "Speech is recognised on this PC, so your voice is not sent away to be transcribed."}</p>
          <div className="obCard">
            <span className={`obStatus ${p.speechReady ? "obStatus-ok" : ""}`}>{p.speechReady ? <Check size={16} /> : <Mic size={16} />}</span>
            <div>
              <strong>{p.speechReady ? "Voice is ready" : "Download the speech model"}</strong>
              <p>{p.speechReady
                ? <>{p.holdToTalk ? "Hold" : "Press"} <Keys shortcut={p.shortcut} /> anywhere in Windows, then speak.</>
                : "A one-time download lets OpenSkydive understand you offline."}</p>
            </div>
            <button type="button" className="obGhost" disabled={p.busy} onClick={p.speechReady ? p.testMicrophone : p.setUpVoice}>
              {p.speechReady ? "Test microphone" : "Set up voice"}
            </button>
          </div>
          <div className="obActions">
            <button type="button" className="obPrimary" disabled={p.busy} onClick={() => p.go(3)}>
              Continue <ArrowRight size={16} />
            </button>
            {!p.speechReady && <button type="button" className="obGhost" disabled={p.busy} onClick={() => p.go(3)}>
              <Keyboard size={15} /> I’ll type for now
            </button>}
          </div>
        </div>
      )}

      {p.step === 3 && (
        <div className="obBody">
          {progress}
          <h1 id="obTitle">How should it start?</h1>
          <p className="obLead">You can change this for any task.</p>
          <div className="obChoices" role="radiogroup" aria-label="First run mode">
            <button type="button" role="radio" aria-checked={p.firstMode === "dry_run"} className="obChoice"
              data-selected={p.firstMode === "dry_run"} onClick={() => p.chooseFirstMode("dry_run")}>
              <Eye size={18} aria-hidden />
              <strong>Show me first</strong>
              <span>It points at what it would click. Nothing on your PC changes. Recommended to start.</span>
            </button>
            <button type="button" role="radio" aria-checked={p.firstMode === "drive"} className="obChoice"
              data-selected={p.firstMode === "drive"} disabled={p.demoMode} onClick={() => p.chooseFirstMode("drive")}>
              <Hand size={18} aria-hidden />
              <strong>Do it for me</strong>
              <span>{p.demoMode ? "Connect an AI to let OpenSkydive click and type." : "It clicks and types for you, and asks before anything risky."}</span>
            </button>
          </div>
          <ul className="obRules" aria-label="Staying in control">
            <li><kbd>Esc</kbd><kbd>Esc</kbd><span>Press Esc twice to stop at once.</span></li>
            <li><MousePointerClick size={16} aria-hidden /><span>Grab the mouse or type and it pauses. Press Resume on the pill to carry on.</span></li>
            <li><Shield size={16} aria-hidden /><span>Buttons like Send, Delete and Pay wait for your OK.</span></li>
          </ul>
          <div className="obActions">
            <button type="button" className="obPrimary" disabled={p.busy} onClick={() => p.finish(p.firstMode)}>
              Start using OpenSkydive <ArrowRight size={16} />
            </button>
            <button type="button" className="obGhost" disabled={p.busy} onClick={p.loadExample}>
              {p.demoMode ? "Load offline demo" : "Try an example"}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
