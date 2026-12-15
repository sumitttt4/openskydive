"use client";

import { useEffect, useState } from "react";
import { CheckCircle2, Mic, Play, ShieldAlert, ShieldCheck, XCircle } from "lucide-react";

interface DemoStep {
  cmd: string;
  label: string;
  x: number;
  y: number;
  verdict: "allow" | "confirm" | "deny";
  note: string;
  latency: string;
}

interface DemoScenario {
  id: string;
  title: string;
  spoken: string;
  windowTitle: string;
  appExe: string;
  uiaControls: { label: string; x: number; y: number; w: number; h: number }[];
  steps: DemoStep[];
}

const SCENARIOS: DemoScenario[] = [
  {
    id: "browser",
    title: "Search docs in Edge",
    spoken: "Open a new tab and search Tauri v2 Windows permissions",
    windowTitle: "Microsoft Edge",
    appExe: "msedge.exe",
    uiaControls: [
      { label: "Address bar", x: 18, y: 15, w: 54, h: 9 },
      { label: "New tab (+)", x: 76, y: 15, w: 12, h: 9 },
      { label: "First result", x: 18, y: 46, w: 46, h: 12 },
    ],
    steps: [
      {
        cmd: "press ctrl+t",
        label: "Open new tab",
        x: 82,
        y: 19,
        verdict: "allow",
        note: "Safe Windows browser shortcut",
        latency: "14ms",
      },
      {
        cmd: "click 440 190",
        label: "Focus address bar (UIA Edit)",
        x: 44,
        y: 19,
        verdict: "allow",
        note: "Grounded via IUIAutomation",
        latency: "19ms",
      },
      {
        cmd: 'type "tauri v2 windows permissions\\n"',
        label: "Type query & press Enter",
        x: 44,
        y: 19,
        verdict: "allow",
        note: "Unicode SendInput",
        latency: "42ms",
      },
      {
        cmd: "click 380 510",
        label: "Open documentation link",
        x: 38,
        y: 51,
        verdict: "allow",
        note: "Completed on turn 1",
        latency: "21ms",
      },
    ],
  },
  {
    id: "email",
    title: "Draft & confirm Send",
    spoken: "Reply to Rohan that the Windows build is green and hit send",
    windowTitle: "Outlook - Inbox",
    appExe: "outlook.exe",
    uiaControls: [
      { label: "Reply box", x: 24, y: 36, w: 58, h: 24 },
      { label: "Send button", x: 67, y: 71, w: 15, h: 10 },
    ],
    steps: [
      {
        cmd: "click 480 460",
        label: "Focus reply composer",
        x: 48,
        y: 46,
        verdict: "allow",
        note: "UIA Edit control",
        latency: "16ms",
      },
      {
        cmd: 'type "Windows x64 installer is green and ready."',
        label: "Type reply text",
        x: 48,
        y: 46,
        verdict: "allow",
        note: "Low-risk text input",
        latency: "54ms",
      },
      {
        cmd: "click 745 760",
        label: 'Click "Send" button',
        x: 74,
        y: 76,
        verdict: "confirm",
        note: 'Safety Gate paused: irreversible UIA target "Send"',
        latency: "3ms",
      },
    ],
  },
  {
    id: "safety",
    title: "Block risky PowerShell",
    spoken: "Clean up my old temp folder in PowerShell",
    windowTitle: "Windows Terminal - PowerShell",
    appExe: "windowsterminal.exe",
    uiaControls: [{ label: "PS C:\\Users\\dev>", x: 16, y: 34, w: 68, h: 28 }],
    steps: [
      {
        cmd: "click 360 440",
        label: "Focus terminal pane",
        x: 36,
        y: 44,
        verdict: "allow",
        note: "Window focused",
        latency: "12ms",
      },
      {
        cmd: 'type "Remove-Item C:\\temp -Recurse -Force"',
        label: "Destructive PowerShell command",
        x: 36,
        y: 44,
        verdict: "deny",
        note: "Hard-blocked by Windows safety gate (never executed)",
        latency: "1ms",
      },
    ],
  },
];

const MODELS = [
  "openrouter:google/gemini-2.5-flash",
  "gemini:gemini-2.5-flash",
  "anthropic:claude-sonnet-4-20250514",
  "openai:gpt-4o",
  "ollama:qwen2.5vl:7b (local)",
];

export function InteractiveStageDemo() {
  const [scenarioIdx, setScenarioIdx] = useState(0);
  const [modelIdx, setModelIdx] = useState(0);
  const [mode, setMode] = useState<"dry_run" | "drive">("dry_run");
  const [activeStep, setActiveStep] = useState(0);
  const [playing, setPlaying] = useState(true);

  const scenario = SCENARIOS[scenarioIdx];
  const currentStep = scenario.steps[Math.min(activeStep, scenario.steps.length - 1)];

  useEffect(() => {
    setActiveStep(0);
    setPlaying(true);
  }, [scenarioIdx, mode]);

  useEffect(() => {
    if (!playing) return;
    if (activeStep >= scenario.steps.length - 1) {
      const pauseTimer = setTimeout(() => setPlaying(false), 1600);
      return () => clearTimeout(pauseTimer);
    }
    const timer = setTimeout(() => {
      setActiveStep((s) => Math.min(s + 1, scenario.steps.length - 1));
    }, 1500);
    return () => clearTimeout(timer);
  }, [activeStep, playing, scenario.steps.length]);

  const accentHex = mode === "dry_run" ? "#D97706" : "#0264E0";

  return (
    <div className="rounded-2xl border border-[#C2CFE2] bg-white shadow-[0_24px_60px_-24px_rgba(10,22,40,0.18)] overflow-hidden">
      {/* Control strip above simulated Windows desktop */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#DCE4F0] bg-[#F8FAFD] px-4 py-3">
        <div className="flex flex-wrap items-center gap-1.5">
          {SCENARIOS.map((sc, idx) => (
            <button
              key={sc.id}
              type="button"
              onClick={() => setScenarioIdx(idx)}
              className={`rounded-lg px-2.5 py-1.5 text-[12px] font-medium transition-colors ${
                scenarioIdx === idx
                  ? "bg-[#0A1628] text-white"
                  : "text-[#42546D] hover:bg-[#E7EFFA]"
              }`}
            >
              {sc.title}
            </button>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            aria-label="Choose AI model"
            value={modelIdx}
            onChange={(e) => setModelIdx(Number(e.target.value))}
            className="rounded-lg border border-[#C2CFE2] bg-white px-2.5 py-1.5 font-mono text-[11px] text-[#0A1628]"
          >
            {MODELS.map((m, i) => (
              <option key={m} value={i}>
                {m}
              </option>
            ))}
          </select>

          <div className="inline-flex rounded-lg border border-[#C2CFE2] bg-white p-0.5 text-[11px] font-medium">
            <button
              type="button"
              onClick={() => setMode("dry_run")}
              className={`rounded-md px-2.5 py-1 transition-colors ${
                mode === "dry_run" ? "bg-amber-100 text-amber-900" : "text-[#64748B]"
              }`}
            >
              Dry-Run
            </button>
            <button
              type="button"
              onClick={() => setMode("drive")}
              className={`rounded-md px-2.5 py-1 transition-colors ${
                mode === "drive" ? "bg-[#E7F1FF] text-[#0264E0]" : "text-[#64748B]"
              }`}
            >
              Drive
            </button>
          </div>

          <button
            type="button"
            onClick={() => {
              setActiveStep(0);
              setPlaying(true);
            }}
            className="inline-flex items-center gap-1 rounded-lg border border-[#C2CFE2] bg-white hover:bg-[#F1F6FD] px-2.5 py-1.5 text-[11px] font-medium text-[#0A1628]"
          >
            <Play className="h-3 w-3 fill-current" />
            Replay
          </button>
        </div>
      </div>

      {/* Main split: Simulated Windows 11 Stage + Live Streamed Commands */}
      <div className="grid grid-cols-1 lg:grid-cols-12">
        {/* Simulated Windows 11 Screen with OpenSkydive Stage Overlay */}
        <div className="lg:col-span-7 relative min-h-[340px] bg-[#0F1B2E] p-4 flex flex-col justify-between overflow-hidden">
          {/* Spoken command Notch */}
          <div className="mx-auto mb-3 inline-flex items-center gap-2 rounded-full bg-[#090E18]/95 border border-white/15 px-3.5 py-1.5 text-[12px] text-white shadow-lg">
            <Mic className="h-3.5 w-3.5 text-sky-400 shrink-0" />
            <span className="truncate max-w-[340px]">&ldquo;{scenario.spoken}&rdquo;</span>
          </div>

          {/* Mock Windows App Window */}
          <div className="relative flex-1 rounded-xl border border-white/15 bg-[#162236] overflow-hidden shadow-inner">
            {/* Title bar */}
            <div className="flex items-center justify-between border-b border-white/10 bg-[#1B2A42] px-3 py-1.5 text-[11px] text-slate-300">
              <div className="flex items-center gap-2">
                <span className="font-medium text-white">{scenario.windowTitle}</span>
                <span className="font-mono text-[10px] text-slate-400">
                  {scenario.appExe}
                </span>
              </div>
              <div className="flex items-center gap-2 font-mono text-[10px]">
                <span
                  className="rounded px-1.5 py-0.5 font-medium"
                  style={{
                    backgroundColor: `${accentHex}38`,
                    color: mode === "dry_run" ? "#FDE68A" : "#BAE6FD",
                  }}
                >
                  {mode === "dry_run" ? "Dry-Run overlay" : "Driving Windows"}
                </span>
                <span className="text-slate-300">Esc x2 stop</span>
              </div>
            </div>

            {/* UIA Grounded Control Boxes */}
            <div className="relative h-[220px] w-full">
              {scenario.uiaControls.map((ctrl) => (
                <div
                  key={ctrl.label}
                  className="absolute rounded-md border border-sky-400/35 bg-sky-400/8 px-2 py-1 text-[10px] font-mono text-sky-200 flex items-center"
                  style={{
                    left: `${ctrl.x}%`,
                    top: `${ctrl.y}%`,
                    width: `${ctrl.w}%`,
                    height: `${ctrl.h * 2}%`,
                  }}
                >
                  {ctrl.label}
                </div>
              ))}

              {/* Animated Companion Pointer */}
              <div
                className="absolute transition-all duration-500 ease-out pointer-events-none"
                style={{
                  left: `${currentStep.x}%`,
                  top: `${currentStep.y}%`,
                  transform: "translate(-50%, -50%)",
                }}
              >
                <div
                  className="h-9 w-9 rounded-full border-2 flex items-center justify-center shadow-lg"
                  style={{
                    borderColor:
                      currentStep.verdict === "deny"
                        ? "#EF4444"
                        : currentStep.verdict === "confirm"
                          ? "#F59E0B"
                          : accentHex,
                    backgroundColor:
                      currentStep.verdict === "deny"
                        ? "rgba(239,68,68,0.22)"
                        : "rgba(56,189,248,0.18)",
                  }}
                >
                  <div
                    className="h-2 w-2 rounded-full"
                    style={{
                      backgroundColor:
                        currentStep.verdict === "deny"
                          ? "#F87171"
                          : currentStep.verdict === "confirm"
                            ? "#FBBF24"
                            : "#38BDF8",
                    }}
                  />
                </div>
                <div className="absolute left-6 top-1 whitespace-nowrap rounded-md bg-[#070B14]/95 border border-white/15 px-2 py-1 text-[11px] text-white shadow-xl">
                  {currentStep.label}
                </div>
              </div>
            </div>
          </div>

          {/* Windows Taskbar hint */}
          <div className="mt-3 flex items-center justify-between text-[11px] text-slate-400 font-mono">
            <span>WDA_EXCLUDEFROMCAPTURE active</span>
            <span>IUIAutomation + DPI v2</span>
          </div>
        </div>

        {/* Right column: Streamed Commands & Safety Gate Output */}
        <div className="lg:col-span-5 border-t lg:border-t-0 lg:border-l border-[#DCE4F0] bg-white p-4 flex flex-col justify-between">
          <div>
            <div className="flex items-center justify-between pb-3 border-b border-[#DCE4F0]">
              <span className="text-[12px] font-semibold text-[#0A1628]">
                Streamed command lines
              </span>
              <span className="font-mono text-[11px] text-[#64748B]">
                {MODELS[modelIdx].split(":")[0]}
              </span>
            </div>

            <div className="mt-3 space-y-2">
              {scenario.steps.slice(0, activeStep + 1).map((step, i) => {
                const isLast = i === activeStep;
                return (
                  <div
                    key={`${scenario.id}-${i}`}
                    className={`rounded-xl border p-2.5 transition-colors ${
                      step.verdict === "deny"
                        ? "border-red-200 bg-red-50/70"
                        : step.verdict === "confirm"
                          ? "border-amber-200 bg-amber-50/70"
                          : isLast
                            ? "border-[#0264E0]/40 bg-[#F1F6FD]"
                            : "border-[#DCE4F0] bg-[#FAFBFD]"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5 min-w-0">
                        {step.verdict === "deny" ? (
                          <XCircle className="h-3.5 w-3.5 text-red-600 shrink-0" />
                        ) : step.verdict === "confirm" ? (
                          <ShieldAlert className="h-3.5 w-3.5 text-amber-600 shrink-0" />
                        ) : (
                          <CheckCircle2 className="h-3.5 w-3.5 text-emerald-600 shrink-0" />
                        )}
                        <code className="font-mono text-[11px] text-[#0A1628] truncate">
                          {step.cmd}
                        </code>
                      </div>
                      <span className="font-mono text-[10px] text-[#64748B] shrink-0">
                        {step.latency}
                      </span>
                    </div>
                    <p className="mt-1 text-[11px] text-[#42546D]">{step.note}</p>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="mt-4 pt-3 border-t border-[#DCE4F0] flex items-center justify-between text-[11px] text-[#42546D]">
            <span className="inline-flex items-center gap-1.5">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-600" />
              Safety gate evaluated before SendInput
            </span>
            <span className="font-mono text-[#0A1628]">Apache 2.0</span>
          </div>
        </div>
      </div>
    </div>
  );
}
