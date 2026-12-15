"use client";

import { useEffect, useState } from "react";
import {
  CheckCircle2,
  Mic,
  Play,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  XCircle,
} from "lucide-react";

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
      { label: "Address bar (UIA Edit)", x: 10, y: 18, w: 60, h: 16 },
      { label: "New tab (+)", x: 74, y: 18, w: 18, h: 16 },
      { label: "Tauri v2 Docs - Windows", x: 10, y: 50, w: 54, h: 20 },
    ],
    steps: [
      {
        cmd: "press ctrl+t",
        label: "Open new tab",
        x: 83,
        y: 26,
        verdict: "allow",
        note: "Safe Windows shortcut",
        latency: "14ms",
      },
      {
        cmd: "click 400 260",
        label: "Focus address bar",
        x: 40,
        y: 26,
        verdict: "allow",
        note: "Grounded via IUIAutomation",
        latency: "19ms",
      },
      {
        cmd: 'type "tauri v2 windows permissions\\n"',
        label: "Type query & press Enter",
        x: 40,
        y: 26,
        verdict: "allow",
        note: "Unicode SendInput",
        latency: "42ms",
      },
      {
        cmd: "click 370 600",
        label: "Open documentation result",
        x: 37,
        y: 60,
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
      { label: "Reply composer (UIA Edit)", x: 10, y: 24, w: 78, h: 34 },
      { label: "Send (Button)", x: 64, y: 68, w: 24, h: 16 },
    ],
    steps: [
      {
        cmd: "click 460 400",
        label: "Focus reply composer",
        x: 46,
        y: 40,
        verdict: "allow",
        note: "UIA Edit control",
        latency: "16ms",
      },
      {
        cmd: 'type "Windows x64 installer is green and ready."',
        label: "Type reply text",
        x: 46,
        y: 40,
        verdict: "allow",
        note: "Low-risk text input",
        latency: "54ms",
      },
      {
        cmd: "click 760 760",
        label: 'Click "Send" button',
        x: 76,
        y: 76,
        verdict: "confirm",
        note: 'Safety Gate paused: irreversible UIA button "Send"',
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
    uiaControls: [{ label: "PS C:\\Users\\dev> _", x: 10, y: 28, w: 78, h: 42 }],
    steps: [
      {
        cmd: "click 360 460",
        label: "Focus terminal pane",
        x: 36,
        y: 46,
        verdict: "allow",
        note: "Window focused",
        latency: "12ms",
      },
      {
        cmd: 'type "Remove-Item C:\\temp -Recurse -Force"',
        label: "Destructive PowerShell command",
        x: 36,
        y: 46,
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
    }, 1450);
    return () => clearTimeout(timer);
  }, [activeStep, playing, scenario.steps.length]);

  const pointerRing =
    currentStep.verdict === "deny"
      ? "#c62828"
      : currentStep.verdict === "confirm"
        ? "#d97757"
        : mode === "dry_run"
          ? "#d97757"
          : "#101318";

  return (
    <div className="space-y-3.5">
      {/* Glaze-styled interactive toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="glaze-seg inline-flex flex-wrap items-center gap-1 rounded-xl p-1">
          {SCENARIOS.map((sc, idx) => (
            <button
              key={sc.id}
              type="button"
              onClick={() => setScenarioIdx(idx)}
              className={`rounded-lg px-3 py-1.5 text-[12.5px] font-medium transition-all cursor-pointer ${
                scenarioIdx === idx
                  ? "bg-[#101318] text-white shadow-sm"
                  : "text-[#4f5661] hover:text-[#101318] hover:bg-[#eceef2]/70"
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
            className="glaze-seg rounded-xl px-3 py-1.5 font-mono text-[11.5px] text-[#101318] border-0 cursor-pointer"
          >
            {MODELS.map((m, i) => (
              <option key={m} value={i}>
                {m}
              </option>
            ))}
          </select>

          <div className="glaze-seg inline-flex rounded-xl p-1 text-[12px] font-medium">
            <button
              type="button"
              onClick={() => setMode("dry_run")}
              className={`rounded-lg px-2.5 py-1 transition-colors cursor-pointer ${
                mode === "dry_run"
                  ? "bg-[#ffe1cf] text-[#b4532f]"
                  : "text-[#4f5661] hover:text-[#101318]"
              }`}
            >
              Dry-Run
            </button>
            <button
              type="button"
              onClick={() => setMode("drive")}
              className={`rounded-lg px-2.5 py-1 transition-colors cursor-pointer ${
                mode === "drive"
                  ? "bg-[#101318] text-white"
                  : "text-[#4f5661] hover:text-[#101318]"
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
            className="glaze-seg inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-[12px] font-medium text-[#101318] hover:bg-white cursor-pointer"
          >
            <Play className="h-3 w-3 fill-current" />
            Replay
          </button>
        </div>
      </div>

      {/* Daylight Windows Desktop Frame (mockups stay true to a real Windows screen) */}
      <div className="wb-card overflow-hidden rounded-[22px]">
        <div className="daylight-wallpaper relative flex flex-col min-h-[420px]">
          {/* True-dark OpenSkydive Notch hanging from top screen edge */}
          <div className="flex justify-center px-4">
            <div className="dark-notch rounded-b-[20px] px-4 py-2.5 w-full max-w-[540px] flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0">
                <span className="relative flex h-2.5 w-2.5 shrink-0">
                  <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-[#d97757] opacity-60" />
                  <span className="relative inline-flex rounded-full h-2.5 w-2.5 bg-[#d97757]" />
                </span>
                <Mic className="h-3.5 w-3.5 text-white/70 shrink-0" />
                <span className="text-[12.5px] text-white/95 truncate">
                  &ldquo;{scenario.spoken}&rdquo;
                </span>
              </div>
              <div className="flex items-center gap-2 shrink-0 font-mono text-[10.5px]">
                <span
                  className={`rounded-md px-2 py-0.5 ${
                    mode === "dry_run"
                      ? "bg-[#d97757]/25 text-[#ffc7b0]"
                      : "bg-emerald-500/20 text-emerald-300"
                  }`}
                >
                  {mode === "dry_run" ? "Dry-Run" : "Driving"}
                </span>
                <span className="text-white/55 hidden sm:inline">Esc x2</span>
              </div>
            </div>
          </div>

          {/* Desktop Workspace: Frosted Windows App + Floating Command Stream */}
          <div className="flex-1 p-4 sm:p-6 grid grid-cols-1 lg:grid-cols-12 gap-4 items-stretch">
            {/* Frosted Windows 11 App Window (72% white glass) */}
            <div className="lg:col-span-7 frosted-window rounded-2xl overflow-hidden flex flex-col">
              {/* Window Title Bar */}
              <div className="flex items-center justify-between px-4 py-2.5 border-b border-[#101622]/[0.08]">
                <div className="flex items-center gap-2 min-w-0">
                  <span className="text-[12.5px] font-medium text-[#101318] truncate">
                    {scenario.windowTitle}
                  </span>
                  <span className="font-mono text-[10.5px] text-[#7c828c]">
                    {scenario.appExe}
                  </span>
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="h-2.5 w-2.5 rounded-full bg-[#101622]/12" />
                  <span className="h-2.5 w-2.5 rounded-full bg-[#101622]/12" />
                  <span className="h-2.5 w-2.5 rounded-full bg-[#101622]/20" />
                </div>
              </div>

              {/* Interactive App Canvas with UIA boxes + True-Dark Companion Pointer */}
              <div className="relative flex-1 min-h-[240px] p-4">
                {scenario.uiaControls.map((ctrl) => (
                  <div
                    key={ctrl.label}
                    className="absolute rounded-xl bg-white/85 border border-[#101622]/[0.1] px-3 py-2 text-[11.5px] font-mono text-[#4f5661] shadow-xs flex items-center"
                    style={{
                      left: `${ctrl.x}%`,
                      top: `${ctrl.y}%`,
                      width: `${ctrl.w}%`,
                      height: `${ctrl.h}%`,
                    }}
                  >
                    {ctrl.label}
                  </div>
                ))}

                {/* OpenSkydive Animated Companion Pointer (stays crisp dark pill on light desktop) */}
                <div
                  className="absolute pointer-events-none transition-all duration-500"
                  style={{
                    left: `${currentStep.x}%`,
                    top: `${currentStep.y}%`,
                    transform: "translate(-50%, -50%)",
                    transitionTimingFunction: "cubic-bezier(0.22, 1.18, 0.36, 1)",
                  }}
                >
                  <div
                    className="h-9 w-9 rounded-full border-2 flex items-center justify-center shadow-md"
                    style={{
                      borderColor: pointerRing,
                      backgroundColor: `${pointerRing}1f`,
                    }}
                  >
                    <div
                      className="h-2.5 w-2.5 rounded-full"
                      style={{ backgroundColor: pointerRing }}
                    />
                  </div>
                  <div className="absolute left-6 top-1 whitespace-nowrap rounded-lg bg-[#101318] text-white px-2.5 py-1 text-[11.5px] font-medium shadow-lg flex items-center gap-1.5">
                    <Sparkles className="h-3 w-3 text-[#d97757]" />
                    {currentStep.label}
                  </div>
                </div>
              </div>
            </div>

            {/* Frosted Streamed Command Pebble */}
            <div className="lg:col-span-5 frosted-window rounded-2xl p-4 flex flex-col justify-between">
              <div>
                <div className="flex items-center justify-between pb-2.5 border-b border-[#101622]/[0.08]">
                  <span className="text-[12.5px] font-medium text-[#101318]">
                    Streamed command lines
                  </span>
                  <span className="font-mono text-[11px] text-[#7c828c]">
                    {MODELS[modelIdx].split(":")[0]}
                  </span>
                </div>

                <div className="mt-3 space-y-2">
                  {scenario.steps.slice(0, activeStep + 1).map((step, i) => (
                    <div
                      key={`${scenario.id}-${i}`}
                      className={`rounded-xl px-3 py-2.5 border transition-colors ${
                        step.verdict === "deny"
                          ? "bg-[#fef2f2] border-[#fecaca]"
                          : step.verdict === "confirm"
                            ? "bg-[#fff6f0] border-[#f9c4a6]"
                            : i === activeStep
                              ? "bg-white border-[#101622]/15 shadow-xs"
                              : "bg-white/60 border-[#101622]/[0.07]"
                      }`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-1.5 min-w-0">
                          {step.verdict === "deny" ? (
                            <XCircle className="h-3.5 w-3.5 text-[#c62828] shrink-0" />
                          ) : step.verdict === "confirm" ? (
                            <ShieldAlert className="h-3.5 w-3.5 text-[#b4532f] shrink-0" />
                          ) : (
                            <CheckCircle2 className="h-3.5 w-3.5 text-[#1f9d48] shrink-0" />
                          )}
                          <code className="font-mono text-[11.5px] text-[#101318] truncate">
                            {step.cmd}
                          </code>
                        </div>
                        <span className="font-mono text-[10.5px] text-[#7c828c] shrink-0">
                          {step.latency}
                        </span>
                      </div>
                      <p className="mt-1 text-[11.5px] text-[#4f5661]">{step.note}</p>
                    </div>
                  ))}
                </div>
              </div>

              <div className="mt-4 pt-2.5 border-t border-[#101622]/[0.08] flex items-center justify-between text-[11px] text-[#4f5661]">
                <span className="inline-flex items-center gap-1.5">
                  <ShieldCheck className="h-3.5 w-3.5 text-[#1f9d48]" />
                  Safety gate active
                </span>
                <span className="font-mono text-[#7c828c]">WDA_EXCLUDEFROMCAPTURE</span>
              </div>
            </div>
          </div>

          {/* Frosted Windows 11 Taskbar */}
          <div className="frosted-taskbar px-4 py-2 flex items-center justify-between text-[11px] text-[#4f5661]">
            <div className="flex items-center gap-2 font-mono text-[10.5px] text-[#7c828c]">
              <span>Windows 11</span>
              <span>·</span>
              <span>DPI v2</span>
            </div>
            <div className="flex items-center gap-2">
              <span className="h-5 w-5 rounded-md bg-[#3d6fa8]/18 border border-[#3d6fa8]/30 inline-block" />
              <span className="h-5 w-5 rounded-md bg-[#d97757]/20 border border-[#d97757]/35 inline-block" />
              <span className="h-5 w-5 rounded-md bg-[#101318]/10 border border-[#101318]/15 inline-block" />
            </div>
            <div className="flex items-center gap-2 font-mono text-[10.5px] text-[#4f5661]">
              <span className="h-1.5 w-1.5 rounded-full bg-[#1f9d48]" />
              <span>OpenSkydive</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
