import {useBuddy} from "./Buddy"
import "./taskPill.css"
import { useEffect, useState, type CSSProperties } from "react";
import { AlertCircle, Check, ClipboardCheck } from "lucide-react";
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
  const [elapsedMs, setElapsedMs] = useState(0);
  const [look, setLook] = useState<OverlayLook>({ style: "capsule", theme: "dark", accent: "#10B981", pet: "" });
  const [shortcut, setShortcut] = useState("Alt+Space");
  const [showPartials, setShowPartials] = useState(true);
  const [agent, setAgent] = useState<AgentStatusEvent | null>(null);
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
    listenEvent<AgentStatusEvent>("agent://status", event=>{setAgent(event);setStopError(false)}).then(subscribe);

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
        <AgentPill agent={agent} dark={look.theme === "dark"} stopError={stopError}
          onStop={() => void api.agentStopRun().catch(() => setStopError(true))}
          onResume={() => void api.agentResumeRun().catch(() => setStopError(true))} />
      ) : <OverlayPill
        look={look}
        phase={status.phase}
        appExe={status.appExe}
        message={status.message}
        partial={showPartials ? status.partialText : ""}
        bars={bars}
        seconds={(elapsedMs / 1000).toFixed(1)}
        shortcut={formatShortcut(shortcut)}
        dragRegion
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
  dark: boolean;
  stopError: boolean;
  onStop: () => void;
  onResume: () => void;
}

/**
 * The running-task pill: an orb that shows what OpenSkydive is doing, the task
 * itself, and one control. Paused runs resume from here, without switching
 * windows, because this overlay never takes focus.
 */
export function AgentPill({ agent, dark, stopError, onStop, onResume }: AgentPillProps) {
  const finished = ["completed", "killed", "error"].includes(agent.phase);
  const paused = agent.phase === "paused";
  const label = taskLabel(agent.task) || PHASE_LABEL[agent.phase];
  const phase = agent.mode === "dry_run" && agent.phase === "acting" ? "Previewing"
    : agent.mode === "dry_run" && agent.phase === "completed" ? "Preview done"
    : PHASE_LABEL[agent.phase];
  return (
    <div role="status" aria-label={`${phase}: ${label}`} data-phase={agent.phase}
      className={`taskPill ${dark ? "taskPill-dark" : "taskPill-light"}`}>
      <span data-tauri-drag-region title="Drag" className={`taskOrb taskOrb-${agent.phase}`} aria-hidden />
      <span className="taskText">
        <small>{phase}</small>
        <strong title={agent.task}>{label}</strong>
      </span>
      {paused && <button type="button" className="taskResume" onClick={onResume}>Resume</button>}
      {!finished && (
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
  idle: { w: 236, h: 38 },
  listening: { w: 340, h: 46 },
  transcribing: { w: 260, h: 40 },
  pasted: { w: 270, h: 40 },
  copied: { w: 300, h: 40 },
  error: { w: 360, h: 46 },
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
}

export function OverlayPill({ look, phase, bars, seconds, shortcut, partial, appExe, message, dragRegion }: OverlayPillProps) {
  const dark = look.theme === "dark";
  const notch = look.style === "notch";
  const bg = dark ? (notch ? "#050505" : "rgba(17,17,17,0.95)") : notch ? "#FFFFFF" : "rgba(255,255,255,0.97)";
  const fg = dark ? "#FFFFFF" : "#111111";
  const muted = dark ? "rgba(255,255,255,0.58)" : "rgba(17,17,17,0.55)";
  const chip = dark ? "rgba(255,255,255,0.10)" : "rgba(17,17,17,0.06)";
  const app = formatApp(appExe);
  const size = NOTCH_SIZES[phase] ?? NOTCH_SIZES.idle;

  const style: CSSProperties & Record<string, string | number> = {
    backgroundColor: bg,
    color: fg,
    "--notch-bg": bg,
    ...(notch
      ? {
          width: size.w,
          height: size.h,
          transition: "width 420ms cubic-bezier(0.32,0.72,0,1), height 420ms cubic-bezier(0.32,0.72,0,1)",
        }
      : { width: 252, height: 48 }),
    boxShadow:
      phase === "listening"
        ? `0 8px 28px rgba(0,0,0,0.28), 0 0 0 1px ${look.accent}55`
        : "0 8px 28px rgba(0,0,0,0.25)",
  };

  const pet = look.petImage ? (
    <img
      src={look.petImage}
      alt=""
      aria-hidden
      draggable={false}
      className={`pet ${PET_ANIMATION[phase]} h-[22px] w-[22px] rounded-full object-cover shrink-0`}
    />
  ) : look.pet ? (
    <span className={`pet ${PET_ANIMATION[phase]} text-[17px] leading-none shrink-0`} aria-hidden>
      {look.pet}
    </span>
  ) : null;

  const liveDot = (
    <span className="relative flex h-2.5 w-2.5 shrink-0">
      <span className="animate-ping absolute inline-flex h-full w-full rounded-full opacity-60" style={{ backgroundColor: look.accent }} />
      <span className="relative inline-flex rounded-full h-2.5 w-2.5" style={{ backgroundColor: look.accent }} />
    </span>
  );

  const check = (
    <span className="flex h-4 w-4 items-center justify-center rounded-full shrink-0" style={{ backgroundColor: look.accent, color: dark ? "#050505" : "#FFFFFF" }}>
      <Check className="h-3 w-3 stroke-[3]" />
    </span>
  );

  return (
    <div
      className={`relative flex items-center justify-between gap-3 ${notch ? "notch-shape px-5" : "rounded-full px-4"} ${
        !notch && !dark ? "border border-black/10" : !notch ? "border border-white/10" : ""
      }`}
      style={style}
      data-tauri-drag-region={dragRegion ? true : undefined}
    >
      {notch && (
        <>
          <span aria-hidden className="notch-ear notch-ear-left" />
          <span aria-hidden className="notch-ear notch-ear-right" />
        </>
      )}

      {phase === "listening" && (
        <>
          <div className="flex items-center gap-2 shrink-0">
            {pet ?? liveDot}
            {notch && app && <span className="text-[11px] max-w-[72px] truncate" style={{ color: muted }}>{app}</span>}
          </div>
          {partial ? (
            <p className="text-[12px] truncate flex-1 font-medium text-center">{partial}</p>
          ) : (
            <div className="flex-1 flex items-center justify-center gap-[3px]" aria-label="Live audio waveform">
              {bars.map((level, idx) => (
                <span
                  key={idx}
                  className="w-[3px] rounded-full transition-[height] duration-75"
                  style={{
                    height: `${Math.max(4, Math.round(level * (notch ? 20 : 22)))}px`,
                    opacity: 0.35 + level * 0.65,
                    backgroundColor: idx % 4 === 1 ? look.accent : fg,
                  }}
                />
              ))}
            </div>
          )}
          <span className="font-mono-code text-[11px] tabular-nums shrink-0" style={{ color: muted }}>
            {message && ["Review","Tap again","Release"].includes(message) ? message+" · " : ""}{seconds}s
          </span>
        </>
      )}

      {phase === "transcribing" && (
        <div className="flex items-center justify-center gap-2.5 w-full">
          {pet}
          <span
            className="h-3.5 w-3.5 rounded-full border-[1.75px] animate-spin"
            style={{ borderColor: chip, borderTopColor: look.accent }}
          />
          <span className="text-[12px] font-medium">Transcribing…</span>
        </div>
      )}

      {phase === "pasted" && (
        <div className="flex items-center justify-center gap-2 w-full">
          {pet ?? check}
          {pet && check}
          <span className="text-[12px] font-medium truncate">
            {message || (app ? `Ready for ${app}` : "OpenSkydive ready")}
          </span>
        </div>
      )}

      {phase === "copied" && (
        <div className="flex items-center justify-center gap-2 w-full">
          {pet}
          <ClipboardCheck className="h-3.5 w-3.5 shrink-0" style={{ color: look.accent }} />
          <span className="text-[12px] font-medium">Copied, press Ctrl + V</span>
        </div>
      )}

      {phase === "error" && (
        <div className="flex items-center gap-2 w-full overflow-hidden" title={message || ""}>
          {pet}
          <AlertCircle className="h-3.5 w-3.5 text-[#F87171] shrink-0" />
          <span className="text-[11.5px] truncate" style={{ color: muted }}>
            {message || "Voice command failed"}
          </span>
        </div>
      )}

      {phase === "idle" && (
        <div className="flex items-center justify-between w-full gap-2">
          <span className="flex items-center gap-2 text-[12px]" style={{ color: muted }}>
            {pet ?? <span className="h-1.5 w-1.5 rounded-full" style={{ backgroundColor: look.accent }} />}
            Ready
          </span>
          <span className="font-mono-code text-[10.5px] px-1.5 py-0.5 rounded truncate" style={{ backgroundColor: chip }}>
            {shortcut}
          </span>
        </div>
      )}
    </div>
  );
}
