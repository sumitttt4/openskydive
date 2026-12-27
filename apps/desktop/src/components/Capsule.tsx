import { ProgressBar, useTaskProgress, type TaskProgress } from "./TaskProgress";
import {useBuddy} from "./Buddy"
import "./taskPill.css"
import { useEffect, useState, type CSSProperties } from "react";
import { api, listenEvent } from "../tauriApi";
import type {
  AgentStatusEvent,
  AppSettings,
  DictationStatusPayload,
  OverlayStyle,
  OverlayTheme,
  RmsPayload,
} from "../types";
import { formatShortcut } from "../customization";
import { voiceProblem } from "../voiceErrors";
import { FluidOrb } from "./FluidOrb";

/** Color and pace of the pill's fluid orb for each state. */
function orbLook(phase: string, speed?: number): { color: string; speed: number } {
  const looks: Record<string, [string, number]> = {
    idle: ["#2a7bff", 0.8], listening: ["#1a73f2", 1.6], capturing: ["#6b5cff", 3], planning: ["#6b5cff", 3],
    acting: ["#1a73f2", 2.4], awaiting_confirm: ["#e39a10", 1.2], paused: ["#8a929b", 0.5],
    completed: ["#13a36a", 0.8], killed: ["#8a929b", 0.4], error: ["#d23b3b", 0.6],
  };
  const [color, pace] = looks[phase] ?? looks.idle;
  return { color, speed: speed ?? pace };
}

const BAR_COUNT = 12;
const DEFAULT_BARS = Array.from({ length: BAR_COUNT }, () => 0.14);
type Phase = DictationStatusPayload["phase"];

function formatApp(exe?: string | null) {
  if (!exe || exe === "unknown.exe") return null;
  const base = exe.replace(/\.exe$/i, "");
  return base.charAt(0).toUpperCase() + base.slice(1);
}

export interface OverlayLook {
  style: OverlayStyle;
  theme: OverlayTheme;
  accent: string;
  pet: string;
  /** Optional uploaded pet picture (data URL); wins over the emoji. */
  petImage?: string;
}

export function lookFromSettings(
  s: Pick<AppSettings, "overlayStyle" | "overlayTheme" | "accentColor" | "pet"> & Partial<Pick<AppSettings, "petImage">>,
): OverlayLook {
  return {
    style: s.overlayStyle ?? "capsule",
    theme: s.overlayTheme ?? "dark",
    accent: s.accentColor || "#10B981",
    pet: s.pet ?? "",
    petImage: s.petImage ?? "",
  };
}

/**
 * Always-on-top dictation overlay window. Rust sizes and positions the transparent,
 * non-focusable window per style (capsule: 260x56 above the taskbar; notch: 400x84 at the top).
 */
export function Capsule() {
  const buddy=useBuddy()
  const [status, setStatus] = useState<DictationStatusPayload>({ phase: "idle", partialText: "", message: null });
  const [bars, setBars] = useState<number[]>(DEFAULT_BARS);
  const [standby,setStandby]=useState(false);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [look, setLook] = useState<OverlayLook>({ style: "capsule", theme: "dark", accent: "#10B981", pet: "" });
  const [shortcut, setShortcut] = useState("Alt+Space");
  const [showPartials, setShowPartials] = useState(true);
  const [agent, setAgent] = useState<AgentStatusEvent | null>(null);
  const progress = useTaskProgress(agent);
  const [stopError, setStopError] = useState(false);
  const [opacity, setOpacity] = useState(100);

  useEffect(() => {
    document.documentElement.classList.add("capsule-mode");
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const subscribe = (fn: () => void) => {
      if (disposed) fn();
      else unlisteners.push(fn);
    };
    listenEvent<AgentStatusEvent>("agent://status", event=>{setStandby(false);setAgent(event);setStopError(false)}).then(subscribe);
    listenEvent<number|null>("standby://level", level=>{
      if(level===null){setStandby(false);setBars(DEFAULT_BARS);return}
      setAgent(null)
      setStandby(true)
      setBars(old=>[...old.slice(1),level])
    }).then(subscribe);

    const applySettings = (s: AppSettings) => {
      setLook(lookFromSettings(s));
      setShortcut(s.shortcut);
      setShowPartials(s.showCapsulePartials);
      setOpacity(s.overlayOpacity ?? 100);
    };
    api.getSettings().then(applySettings).catch(() => {});
    listenEvent<AppSettings>("settings://updated", applySettings).then(subscribe);

    listenEvent<RmsPayload>("dictation://rms", (payload) => {
      if (payload.bars && payload.bars.length === BAR_COUNT) setBars(payload.bars);
      setElapsedMs(payload.elapsedMs || 0);
    }).then(subscribe);

    listenEvent<DictationStatusPayload>("dictation://status", (payload) => {
      setStandby(false);
      if (payload.phase === "listening") setAgent(null);
      setStatus(payload);
      if (payload.phase !== "listening") setBars(DEFAULT_BARS);
      if (payload.phase === "listening" && !payload.partialText) setElapsedMs(0);
    }).then(subscribe);

    return () => {
      disposed = true;
      document.documentElement.classList.remove("capsule-mode");
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  if(buddy)return <div className="h-screen flex items-center">
    <span data-tauri-drag-region title="Drag voice island" className="cursor-grab rounded-l-full bg-zinc-900 px-2 py-2 text-white">⠿</span>
    {buddy}
  </div>

  return (
    <div
      className={`h-screen w-screen flex justify-center bg-transparent select-none overflow-hidden ${
        look.style === "notch" ? "items-start" : "items-center p-1"
      }`}
      style={{ opacity: Math.min(100, Math.max(30, opacity)) / 100 }}
    >
      {agent && agent.phase !== "idle" && status.phase !== "listening" && status.phase !== "transcribing" ? (
        <AgentPill agent={agent} progress={progress} dark={look.theme === "dark"} stopError={stopError}
          onStop={() => void api.agentStopRun().catch(() => setStopError(true))}
          onResume={() => void api.agentResumeRun().catch(() => setStopError(true))}
          onAnswer={approved => {
            const c = agent.confirm;
            if (c) void api.agentConfirmStep(approved, c.runId, c.stepIndex, false).catch(() => setStopError(true));
          }} />
      ) : <OverlayPill
        look={look}
        phase={standby?"listening":status.phase}
        appExe={status.appExe}
        message={standby?"Standby":status.message}
        partial={!standby&&showPartials ? status.partialText : ""}
        bars={bars}
        seconds={(elapsedMs / 1000).toFixed(1)}
        shortcut={formatShortcut(shortcut)}
        dragRegion
        onStop={() => void api.cancelVoice().catch(() => undefined)}
      />}
    </div>
  );
}

// ------------------------------------------------------------------ task pill

const PHASE_LABEL: Record<AgentStatusEvent["phase"], string> = {
  idle: "Ready",
  capturing: "Looking",
  planning: "Thinking",
  acting: "Working",
  awaiting_confirm: "Approve in OpenSkydive",
  paused: "Paused",
  completed: "Done",
  killed: "Stopped",
  error: "Something went wrong",
};

/** Shortens a spoken or typed task to a short label, as in "Play 2048". */
export function taskLabel(task: string): string {
  const clean = task.replace(/\s+/g, " ").trim().replace(/[.!?]+$/, "");
  if (!clean) return "";
  return clean.charAt(0).toUpperCase() + clean.slice(1);
}

interface AgentPillProps {
  agent: AgentStatusEvent;
  progress?: TaskProgress | null;
  dark: boolean;
  stopError: boolean;
  onStop: () => void;
  onResume: () => void;
  /** Approve or skip the step waiting for approval. Absent: approval happens in the dashboard. */
  onAnswer?: (approved: boolean) => void;
}

/**
 * The running-task pill: an orb that shows what OpenSkydive is doing, the task
 * itself, and one control. Paused runs resume from here, without switching
 * windows, because this overlay never takes focus.
 */
export function AgentPill({ agent, progress, dark, stopError, onStop, onResume, onAnswer }: AgentPillProps) {
  const finished = ["completed", "killed", "error"].includes(agent.phase);
  const paused = agent.phase === "paused";
  // Windows Hello approvals must happen in the dashboard.
  const asking = agent.phase === "awaiting_confirm" && !!agent.confirm && !!onAnswer
    && localStorage.getItem("hello-confirm") !== "1";
  const counting = progress && !finished && !asking;
  const label = asking ? agent.confirm!.commandLabel : agent.phase==="error"&&agent.message ? agent.message : (counting && taskLabel(progress.part)) || taskLabel(agent.task) || PHASE_LABEL[agent.phase];
  const phase = agent.mode === "dry_run" && agent.phase === "acting" ? "Previewing"
    : agent.mode === "dry_run" && agent.phase === "completed" ? "Preview done"
    : asking ? "Approve this step?"
    : counting && !paused ? `${progress.done}/${progress.total} done`
    : PHASE_LABEL[agent.phase];
  return (
    <div role="status" aria-label={`${phase}: ${label}`} data-phase={agent.phase}
      className={`taskPill ${dark ? "taskPill-dark" : "taskPill-light"}`}>
      <span data-tauri-drag-region title="Drag" className={`taskOrb taskOrb-${agent.phase}`} aria-hidden>
        <FluidOrb {...orbLook(agent.phase)} />
      </span>
      <span className="taskText">
        <small>{phase}</small>
        <strong title={agent.task}>{label}</strong>
        {counting && <ProgressBar {...progress} />}
      </span>
      {paused && <button type="button" className="taskResume" onClick={onResume}>Resume</button>}
      {asking && <>
        <button type="button" className="taskSkip" onClick={() => onAnswer!(false)} title="Skip and stop the task" aria-label="Skip this step">Skip</button>
        <button type="button" className="taskApprove" onClick={() => onAnswer!(true)} title={agent.confirm!.reason}>Approve</button>
      </>}
      {!finished && !asking && (
        <button type="button" className="taskStop" onClick={onStop}
          title="Stop (or press Esc twice)" aria-label={stopError ? "Press Esc twice to stop" : "Stop task"}>
          {stopError ? <span className="text-[10px] font-semibold">Esc×2</span> : <span className="taskStopIcon" />}
        </button>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ shared pill

const NOTCH_SIZES: Record<Phase, { w: number; h: number }> = {
  idle: { w: 260, h: 50 },
  listening: { w: 340, h: 54 },
  transcribing: { w: 280, h: 50 },
  pasted: { w: 300, h: 50 },
  copied: { w: 300, h: 50 },
  error: { w: 360, h: 54 },
};

const PET_ANIMATION: Record<Phase, string> = {
  idle: "pet-idle",
  listening: "pet-listen",
  transcribing: "pet-think",
  pasted: "pet-happy",
  copied: "pet-happy",
  error: "pet-sad",
};

export interface OverlayPillProps {
  look: OverlayLook;
  phase: Phase;
  bars: number[];
  seconds: string;
  shortcut: string;
  partial?: string;
  appExe?: string | null;
  message?: string | null;
  dragRegion?: boolean;
  /** Throws away what was said, while it is being worked out. */
  onStop?: () => void;
}

/** Keeps the end of a live transcript, where the newest words are. */
export function latestWords(text?: string, max = 34): string {
  const clean = (text ?? "").replace(/\s+/g, " ").trim();
  if (clean.length <= max) return clean;
  const tail = clean.slice(-max);
  // Drop a cut-off first word, but keep it when the cut falls between words.
  const cutMidWord = clean[clean.length - max - 1] !== " ";
  return "…" + (cutMidWord ? tail.slice(tail.indexOf(" ") + 1) : tail);
}

export function OverlayPill({ look, phase, bars, seconds, shortcut, partial, appExe, message, dragRegion, onStop }: OverlayPillProps) {
  const dark = look.theme === "dark";
  const notch = look.style === "notch";
  const app = formatApp(appExe);
  const size = NOTCH_SIZES[phase] ?? NOTCH_SIZES.idle;
  const level = bars.length ? bars.reduce((a, b) => a + b, 0) / bars.length : 0;
  const problem = phase === "error" ? voiceProblem(message) : null;
  const finishHint = message === "Review" ? "Pause to review"
    : message === "Tap again" ? `${shortcut} to finish`
    : message === "Change" ? "Task on hold" : message === "Release" ? "Release to finish" : "Listening";

  const [label, main] = {
    idle: ["Ready", "Say a task"],
    listening: message==="Standby"?["Local microphone","Listening…"]:[`${finishHint} · ${seconds}s`, latestWords(partial) || (message === "Change" ? "Say what to change" : "Listening…")],
    transcribing: message ? ["First use takes longer", latestWords(partial) || `${message}…`] : ["On it", latestWords(partial) || "Starting…"],
    pasted: ["Done", message || (app ? `Ready for ${app}` : "OpenSkydive ready")],
    copied: ["Copied", "Press Ctrl + V to paste"],
    error: [problem?.hint ?? "", problem?.title ?? "Voice command failed"],
  }[phase] ?? ["", ""];

  const orbPhase = { idle: "idle", listening: "listening", transcribing: "planning", pasted: "completed", copied: "completed", error: "error" }[phase];
  const pet = look.petImage ? (
    <img src={look.petImage} alt="" aria-hidden draggable={false}
      className={`pet ${PET_ANIMATION[phase]} h-[30px] w-[30px] rounded-full object-cover shrink-0`} />
  ) : look.pet ? (
    <span className={`pet ${PET_ANIMATION[phase]} text-[22px] leading-none shrink-0`} aria-hidden>{look.pet}</span>
  ) : null;

  const style: CSSProperties & Record<string, string | number> = notch
    ? {
        "--notch-bg": dark ? "#050505" : "#FFFFFF",
        width: size.w,
        height: size.h,
        transition: "width 420ms cubic-bezier(0.32,0.72,0,1), height 420ms cubic-bezier(0.32,0.72,0,1)",
      }
    : {};

  return (
    <div role="status" aria-label={`${main}. ${label}`} data-phase={phase}
      className={`taskPill ${dark ? "taskPill-dark" : "taskPill-light"} ${notch ? "notch-shape taskPill-notch" : ""}`}
      style={style} data-tauri-drag-region={dragRegion ? true : undefined}>
      {notch && <>
        <span aria-hidden className="notch-ear notch-ear-left" />
        <span aria-hidden className="notch-ear notch-ear-right" />
      </>}
      {pet ?? <span aria-hidden className={`taskOrb taskOrb-${orbPhase}`}
        style={phase === "listening" ? { transform: `scale(${(0.86 + Math.min(1, level * 1.6) * 0.3).toFixed(3)})` } : undefined}>
        <FluidOrb {...orbLook(orbPhase, phase === "listening" ? 1 + Math.min(1, level * 1.6) * 3 : undefined)} />
      </span>}
      <span className="taskText">
        <small>{label}</small>
        <strong title={phase === "error" ? message ?? "" : undefined}>{main}</strong>
      </span>
      {phase==="listening"&&<span className="voiceWave" aria-hidden="true">
        {bars.slice(-12).map((level,i)=><i key={i} style={{height:3+Math.round(21*Math.max(0,Math.min(1,level)))}}/>)}
      </span>}
      {phase === "idle" && <span className="taskKeys">{shortcut}</span>}
      {phase === "transcribing" && onStop && (
        <button type="button" className="taskStop" onClick={onStop} title="Stop (or press Esc)" aria-label="Stop">
          <span className="taskStopIcon" />
        </button>
      )}
    </div>
  );
}
