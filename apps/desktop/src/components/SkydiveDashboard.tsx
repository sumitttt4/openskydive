import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  AppWindow,
  Camera,
  Check,
  CheckCircle2,
  Cpu,
  History,
  Mic,
  Pause,
  Play,
  RefreshCw,
  Shield,
  ShieldAlert,
  Sparkles,
  Square,
  Sun,
  Moon,
  Trash2,
  XCircle,
} from "lucide-react";
import { api, listenEvent } from "../tauriApi";
import type {
  AgentMode,
  AgentRunRecord,
  AgentStatusEvent,
  AgentStepEvent,
  AppSettings,
  AudioDeviceInfo,
  CapturePreviewPayload,
  ModelDescriptor,
  WindowTargetInfo,
} from "../types";

import { starters, historyKey, keepRecent, parseWorkflows, readSnapshots, readWorkspace, withContext, workspaceKey, type Workspace, type Snapshot } from "../workflows";

type TabId = "console" | "models" | "voice" | "safety" | "history";

interface ProviderPreset {
  id: string;
  label: string;
  badge: string;
  spec: string;
  baseUrl: string;
  needsKey: boolean;
  hint: string;
}

const PROVIDER_PRESETS: ProviderPreset[] = [
  {
    id: "demo",
    label: "Demo (Scripted Offline)",
    badge: "No key",
    spec: "demo:scripted",
    baseUrl: "",
    needsKey: false,
    hint: "Dry-Run only. Preview a scripted action without clicking or sending screenshots to a provider.",
  },
  {
    id: "openrouter",
    label: "OpenRouter",
    badge: "Vision models",
    spec: "openrouter:google/gemini-2.5-flash",
    baseUrl: "https://openrouter.ai/api/v1",
    needsKey: true,
    hint: "One key for Gemini, Claude, GPT, Qwen-VL, and 200+ vision models.",
  },
  {
    id: "gemini",
    label: "Google Gemini",
    badge: "Fast vision",
    spec: "gemini:gemini-2.5-flash",
    baseUrl: "",
    needsKey: true,
    hint: "Direct Gemini streaming API with native image + 0..1000 coordinate grounding.",
  },
  {
    id: "openai",
    label: "OpenAI",
    badge: "GPT vision",
    spec: "openai:gpt-4o",
    baseUrl: "https://api.openai.com/v1",
    needsKey: true,
    hint: "Direct OpenAI Chat Completions streaming with vision.",
  },
  {
    id: "anthropic",
    label: "Anthropic Claude",
    badge: "Claude",
    spec: "anthropic:claude-sonnet-4-20250514",
    baseUrl: "",
    needsKey: true,
    hint: "Direct Anthropic Messages streaming API.",
  },
  {
    id: "ollama",
    label: "Ollama",
    badge: "Local default",
    spec: "ollama:qwen2.5vl:7b",
    baseUrl: "http://localhost:11434/v1",
    needsKey: false,
    hint: "Run Qwen2.5-VL, UI-TARS, or Gemma vision models locally on your Windows GPU.",
  },
  {
    id: "lmstudio",
    label: "LM Studio",
    badge: "Local default",
    spec: "lmstudio:your-model-id",
    baseUrl: "http://localhost:1234/v1",
    needsKey: false,
    hint: "Start the local server and replace your-model-id with your loaded vision model ID.",
  },
  {
    id: "openai-compatible",
    label: "Custom endpoint",
    badge: "Bring your server",
    spec: "openai-compatible:your-model-id",
    baseUrl: "",
    needsKey: false,
    hint: "Use vLLM or another server supporting streaming Chat Completions with images.",
  },
];

function providerId(spec: string) {
  return spec.split(":", 1)[0].trim().toLowerCase();
}

interface Props {
  settings: AppSettings;
  models: ModelDescriptor[];
  onSettingsChanged: (next: AppSettings) => void;
  onModelsChanged: (next: ModelDescriptor[]) => void;
}

export function SkydiveDashboard({
  settings,
  models,
  onSettingsChanged,
  onModelsChanged,
}: Props) {
  const [tab, setTab] = useState<TabId>("console");
  const [taskInput, setTaskInput] = useState("");
  const [status, setStatus] = useState<AgentStatusEvent | null>(null);
  const [steps, setSteps] = useState<AgentStepEvent[]>([]);
  const [windows, setWindows] = useState<WindowTargetInfo[]>([]);
  const [targetHwnd, setTargetHwnd] = useState<number | null>(null);
  const [preview, setPreview] = useState<CapturePreviewPayload | null>(null);
  const [capturingPreview, setCapturingPreview] = useState(false);
  const [runs, setRuns] = useState<AgentRunRecord[]>([]);
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [testResult, setTestResult] = useState<{ ok: boolean; text: string } | null>(null);
  const [testingProvider, setTestingProvider] = useState(false);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [newSensitiveApp, setNewSensitiveApp] = useState("");

  const [workspace, setWorkspace] = useState(readWorkspace);
  const [snapshots, setSnapshots] = useState(readSnapshots);
  const [attach, setAttach] = useState(false);
  const [includeContext, setIncludeContext] = useState(false);
  const [starting, setStarting] = useState(false);

  function persist(patch: Partial<Workspace>) {
    try {
      const next = { ...workspace, ...patch };
      localStorage.setItem(workspaceKey, JSON.stringify(next));
      setWorkspace(next);
    } catch { setErrorBanner("Local storage full. Remove saved screenshots or tasks."); }
  }

  function saveTasks(tasks: string[]) {
    try {
      persist({ saved: parseWorkflows(JSON.stringify([...new Set([...tasks, ...workspace.saved])])) });
    } catch (error) { setErrorBanner(String(error)); }
  }

  function storeSnapshots(next: Snapshot[]) {
    if (next.length) localStorage.setItem(historyKey, JSON.stringify(next));
    else localStorage.removeItem(historyKey);
    setSnapshots(next);
  }

  const isRunning = useMemo(() => {
    if (!status) return false;
    return ["capturing", "planning", "acting", "awaiting_confirm", "paused"].includes(status.phase);
  }, [status]);

  const saveAgentSettings = useCallback(
    async (patch: Partial<AppSettings["agent"]>) => {
      const provider = providerId(patch.modelSpec ?? settings.agent.modelSpec);
      const changed = provider !== providerId(settings.agent.modelSpec);
      const baseUrl = patch.baseUrl ?? (changed
        ? PROVIDER_PRESETS.find((item) => item.id === provider)?.baseUrl ?? ""
        : settings.agent.baseUrl);
      if (patch.modelSpec !== undefined || patch.baseUrl !== undefined || patch.apiKey !== undefined) {
        setTestResult(null);
      }
      const next: AppSettings = {
        ...settings,
        agent: {
          ...settings.agent, ...patch, baseUrl,
          apiKey: changed || baseUrl !== settings.agent.baseUrl
            ? "" : patch.apiKey ?? settings.agent.apiKey,
        },
      };
      const saved = await api.updateSettings(next);
      onSettingsChanged(saved);
    },
    [settings, onSettingsChanged],
  );

  const refreshWindows = useCallback(async () => {
    const list = await api.agentListWindows();
    setWindows(list);
  }, []);

  const refreshRuns = useCallback(async () => {
    const list = await api.agentListRuns(50);
    setRuns(list);
  }, []);

  useEffect(() => {
    refreshWindows();
    refreshRuns();
    api.listInputDevices().then(setDevices).catch(() => {});
  }, [refreshWindows, refreshRuns]);

  useEffect(() => {
    let disposed = false;
    let unStatus: (() => void) | undefined;
    let unStep: (() => void) | undefined;

    listenEvent<AgentStatusEvent>("agent://status", (ev) => {
      setStatus(ev);
      if (["completed", "killed", "error"].includes(ev.phase)) {
        refreshRuns();
      }
    }).then((fn) => { if (disposed) fn(); else unStatus = fn; });

    listenEvent<AgentStepEvent>("agent://step", (ev) => {
      setSteps((prev) => prev[0]?.runId === ev.runId ? [...prev, ev] : [ev]);
    }).then((fn) => { if (disposed) fn(); else unStep = fn; });

    return () => {
      disposed = true;
      unStatus?.();
      unStep?.();
    };
  }, [refreshRuns]);

  const handleRunTask = async (overrideTask?: string) => {
    const prompt = (overrideTask ?? taskInput).trim();
    if (!prompt || starting || isRunning) return;
    if (settings.agent.mode === "target_app" && !targetHwnd) {
      setErrorBanner("Choose a target window first.");
      return;
    }
    setStarting(true);
    setErrorBanner(null);
    setSteps([]);
    try {
      const snapshot = attach && settings.agent.mode !== "target_app" ? await api.agentCapturePreview(
        settings.agent.mode === "target_app" ? targetHwnd : null
      ) : null;
      const id = await api.agentStartRun({
        task: withContext(prompt, workspace.context, includeContext),
        mode: settings.agent.mode,
        provider: {
          modelSpec: settings.agent.modelSpec,
          apiKey: settings.agent.apiKey,
          baseUrl: settings.agent.baseUrl,
        },
        targetHwnd: settings.agent.mode === "target_app" ? targetHwnd : null,
        maxTurns: settings.agent.maxTurns,
        safety: {
          confirmThreshold: settings.agent.confirmThreshold,
          sensitiveApps: settings.agent.sensitiveApps,
        },
      });
      setAttach(false);
      setIncludeContext(false);
      if (snapshot) {
        try { storeSnapshots(keepRecent(snapshots, { id, jpeg: snapshot.frame.jpegBase64 })); }
        catch { setErrorBanner("Task started, but its screenshot could not be saved."); }
      }
      await refreshRuns().catch(() => setErrorBanner("Could not refresh history."));
    } catch (err) {
      setErrorBanner(String(err));
    } finally { setStarting(false); }
  };

  const handleCapturePreview = async () => {
    if (settings.agent.mode === "target_app" && !targetHwnd) {
      setErrorBanner("Choose a target window first.");
      return;
    }
    setCapturingPreview(true);
    setErrorBanner(null);
    try {
      const snap = await api.agentCapturePreview(
        settings.agent.mode === "target_app" ? targetHwnd : null,
      );
      setPreview(snap);
    } catch (err) {
      setErrorBanner(String(err));
    } finally {
      setCapturingPreview(false);
    }
  };

  const handleTestProvider = async () => {
    setTestingProvider(true);
    setTestResult(null);
    try {
      const msg = await api.agentTestProvider({
        modelSpec: settings.agent.modelSpec,
        apiKey: settings.agent.apiKey,
        baseUrl: settings.agent.baseUrl,
      });
      setTestResult({ ok: true, text: msg });
    } catch (err) {
      setTestResult({ ok: false, text: String(err) });
    } finally {
      setTestingProvider(false);
    }
  };

  const toggleTheme = async () => {
    const nextTheme = settings.appTheme === "dark" ? "light" : "dark";
    const saved = await api.updateSettings({ ...settings, appTheme: nextTheme });
    onSettingsChanged(saved);
  };

  const modeMeta: Record<AgentMode, { label: string; desc: string; dot: string }> = {
    dry_run: {
      label: "Dry-Run",
      desc: "Plans & draws live screen overlays; clicks nothing",
      dot: "bg-amber-400",
    },
    drive: {
      label: "Drive",
      desc: "Live Windows mouse & keyboard with safety gate",
      dot: "bg-sky-400",
    },
    target_app: {
      label: "Target App",
      desc: "After Run, focus the selected window within 5 seconds. Input stops on focus loss.",
      dot: "bg-violet-400",
    },
  };

  return (
    <div className="h-screen w-screen flex bg-canvas text-ink overflow-hidden select-none">
      {/* Sidebar */}
      <aside className="w-[228px] shrink-0 border-r border-line bg-surface flex flex-col justify-between p-4">
        <div>
          <div className="flex items-center justify-between mb-6 px-1">
            <div className="flex items-center gap-2.5">
              <div className="h-8 w-8 rounded-lg bg-sky-500/15 border border-sky-400/30 flex items-center justify-center text-sky-400">
                <Sparkles className="h-4 w-4" />
              </div>
              <div>
                <div className="text-[14px] font-semibold tracking-tight leading-none">
                  OpenSkydive
                </div>
                <div className="text-[11px] text-muted mt-0.5 font-mono">
                  Windows v0.1
                </div>
              </div>
            </div>
            <button
              type="button"
              onClick={toggleTheme}
              title="Toggle theme"
              className="p-1.5 rounded-md text-muted hover:text-ink hover:bg-subtle transition-colors"
            >
              {settings.appTheme === "dark" ? (
                <Sun className="h-3.5 w-3.5" />
              ) : (
                <Moon className="h-3.5 w-3.5" />
              )}
            </button>
          </div>

          <nav className="space-y-1">
            {(
              [
                ["console", "Mission Control", Activity],
                ["models", "Models & Keys", Cpu],
                ["voice", "Voice & Hotkey", Mic],
                ["safety", "Safety & Hooks", Shield],
                ["history", "Run History", History],
              ] as const
            ).map(([id, label, Icon]) => {
              const active = tab === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => setTab(id)}
                  className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-[13px] font-medium transition-colors ${
                    active
                      ? "bg-sky-500/12 text-sky-400 border border-sky-500/25"
                      : "text-muted hover:text-ink hover:bg-subtle border border-transparent"
                  }`}
                >
                  <Icon className="h-4 w-4 shrink-0" />
                  <span>{label}</span>
                </button>
              );
            })}
          </nav>
        </div>

        {/* Bottom safety & hotkey card */}
        <div className="rounded-xl border border-line bg-subtle/60 p-3 space-y-2">
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-muted">Killswitch</span>
            <span className="font-mono text-emerald-400 font-medium">Esc x2</span>
          </div>
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-muted">Voice Command</span>
            <span className="font-mono text-ink font-medium">{settings.shortcut}</span>
          </div>
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-muted">Active Model</span>
            <span
              className="font-mono text-sky-400 truncate max-w-[115px]"
              title={settings.agent.modelSpec}
            >
              {settings.agent.modelSpec}
            </span>
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 overflow-y-auto p-6">
        {errorBanner && (
          <div className="mb-4 rounded-xl border border-danger-line bg-danger-bg px-4 py-3 text-[13px] text-danger flex items-center justify-between">
            <span>{errorBanner}</span>
            <button
              type="button"
              onClick={() => setErrorBanner(null)}
              className="text-xs underline ml-3"
            >
              Dismiss
            </button>
          </div>
        )}

        {/* TAB 1: MISSION CONTROL */}
        {tab === "console" && (
          <div className="max-w-5xl mx-auto space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="font-display text-[26px] leading-tight">
                  Windows Voice & Screen Agent
                </h1>
                <p className="text-[13px] text-muted mt-0.5">
                  Talk or type a Windows task. OpenSkydive streams your screen + UI Automation tree to any model.
                </p>
              </div>
              <div className="flex items-center gap-2">
                {isRunning && (
                  <button
                    type="button"
                    onClick={() => api.agentStopRun()}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-red-600 hover:bg-red-500 text-white px-3.5 py-2 text-[12px] font-semibold shadow-sm"
                  >
                    <Square className="h-3.5 w-3.5 fill-current" />
                    Stop (Esc x2)
                  </button>
                )}
              </div>
            </div>

            {/* Mode Switcher */}
            <div className="grid grid-cols-3 gap-2.5">
              {(["dry_run", "drive", "target_app"] as AgentMode[]).map((m) => {
                const active = settings.agent.mode === m;
                const info = modeMeta[m];
                return (
                  <button
                    key={m}
                    type="button"
                    disabled={isRunning || starting || (providerId(settings.agent.modelSpec) === "demo" && m !== "dry_run")}
                    onClick={() => saveAgentSettings({ mode: m })}
                    className={`text-left rounded-xl border p-3.5 transition-all ${
                      active
                        ? "border-sky-400/60 bg-sky-500/8 shadow-sm"
                        : "border-line bg-surface hover:border-line-strong"
                    }`}
                  >
                    <div className="flex items-center gap-2">
                      <span className={`h-2 w-2 rounded-full ${info.dot}`} />
                      <span className="text-[13px] font-semibold">{info.label}</span>
                    </div>
                    <p className="text-[11px] text-muted mt-1 leading-snug">{info.desc}</p>
                  </button>
                );
              })}
            </div>

            {/* Target Window selector when in Target App mode */}
            {settings.agent.mode === "target_app" && (
              <div className="rounded-xl border border-violet-400/35 bg-violet-500/6 p-3.5 flex items-center gap-3">
                <AppWindow className="h-4 w-4 text-violet-400 shrink-0" />
                <select
                  value={targetHwnd ?? ""}
                  onChange={(e) => setTargetHwnd(e.target.value ? Number(e.target.value) : null)}
                  className="flex-1 rounded-lg border border-line bg-surface px-3 py-1.5 text-[12px] text-ink"
                >
                  <option value="">Select a window</option>
                  {windows.map((w) => (
                    <option key={w.hwnd} value={w.hwnd}>
                      {w.appExe} - {w.title}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  onClick={refreshWindows}
                  className="inline-flex items-center gap-1 rounded-lg border border-line bg-surface px-2.5 py-1.5 text-[12px] text-muted hover:text-ink"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                  Refresh
                </button>
              </div>
            )}

            {!workspace.onboarded ? (
              <section className="rounded-2xl border border-line bg-surface p-5 space-y-3 text-sm">
                <h2 className="font-semibold">Your first Windows task</h2>
                <p>1. Close private windows. The offline demo reads your screen and previews a scripted click without sending input.</p>
                <p>2. Load the demo, then press Dry-Run below. Press Esc twice to stop.</p>
                <p>3. For real tasks, choose a vision model and test the connection. Cloud providers receive screen content even in Dry-Run.</p>
                <div className="flex flex-wrap gap-4">
                  <button className="text-sky-400" disabled={isRunning || starting} onClick={async () => {
                    try {
                      await saveAgentSettings({ mode: "dry_run" });
                      setTaskInput("Show me a control in the current window");
                      setIncludeContext(false);
                      setAttach(false);
                    } catch (err) { setErrorBanner(String(err)); }
                  }}>{providerId(settings.agent.modelSpec) === "demo" ? "Load demo task" : "Prepare Dry-Run with current provider"}</button>
                  <button className="underline" onClick={() => setTab("models")}>Choose model</button>
                  <button className="text-muted" onClick={() => persist({ onboarded: true })}>Dismiss guide</button>
                </div>
              </section>
            ) : <button className="text-xs underline text-muted" onClick={() => persist({ onboarded: false })}>Show setup guide</button>}

            {/* Command Bar */}
            <form
              onSubmit={(e) => {
                e.preventDefault();
                handleRunTask();
              }}
              className="rounded-2xl border border-line bg-surface p-3 shadow-sm space-y-3"
            >
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={taskInput}
                  onChange={(e) => setTaskInput(e.target.value)}
                  placeholder='Tell OpenSkydive what to do (e.g., "Open Chrome, search Tauri v2, and open the first result")'
                  className="flex-1 bg-transparent px-2 py-2 text-[14px] text-ink placeholder:text-faint focus:outline-none select-text"
                />
                <button
                  type="button"
                  onClick={() => api.startManualRecording()}
                  title={`Speak a command (${settings.shortcut})`}
                  className="p-2.5 rounded-xl border border-line hover:bg-subtle text-muted hover:text-sky-400 transition-colors"
                >
                  <Mic className="h-4 w-4" />
                </button>
                <button
                  type="submit"
                  disabled={starting || isRunning || !taskInput.trim()}
                  className="inline-flex items-center gap-1.5 rounded-xl bg-sky-500 hover:bg-sky-400 disabled:opacity-45 text-slate-950 font-semibold px-4 py-2.5 text-[13px] transition-colors"
                >
                  <Play className="h-3.5 w-3.5 fill-current" />
                  {settings.agent.mode === "dry_run" ? "Dry-Run" : "Run"}
                </button>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-2.5 px-1 text-[11px] text-muted">
                <div className="flex flex-wrap gap-1.5">
                  {[
                    "Inspect this window and click the search bar",
                    "Open Notepad and draft a quick meeting checklist",
                    "Switch to the browser and open GitHub",
                  ].map((sample) => (
                    <button
                      key={sample}
                      type="button"
                      onClick={() => setTaskInput(sample)}
                      className="rounded-md bg-subtle hover:bg-line/60 px-2 py-1 text-[11px] text-ink-soft transition-colors"
                    >
                      {sample}
                    </button>
                  ))}
                </div>
                <button
                  type="button"
                  onClick={() => setTab("models")}
                  className="font-mono text-sky-400 hover:underline"
                >
                  {settings.agent.modelSpec}
                </button>
              </div>
              <div className="flex flex-wrap gap-4 text-xs text-muted">
                <button type="button" className="text-sky-400 disabled:opacity-50" disabled={!taskInput.trim()}
                  onClick={() => saveTasks([taskInput.trim()])}>{workspace.saved.includes(taskInput.trim()) ? "Saved" : "Save workflow"}</button>
                {settings.agent.mode !== "target_app" && <label><input type="checkbox" checked={attach} onChange={e => setAttach(e.target.checked)} /> Save a local screenshot before this run (up to 5 retained)</label>}
                {workspace.context.trim() && <label><input type="checkbox" checked={includeContext} onChange={e => setIncludeContext(e.target.checked)} /> Include preferences in this prompt and run history</label>}
              </div>
            </form>

            <details className="rounded-2xl border border-line p-4 text-sm">
              <summary className="cursor-pointer font-medium">Workflows · {workspace.saved.length} saved</summary>
              <p className="my-3 text-muted">Load a task to review and edit it before running. Imported text can contain unsafe instructions.</p>
              {[workspace.saved, starters].map((items, group) => (
                <section key={group}>
                  <h3 className="text-xs text-muted mt-4">{group ? "Community starters" : "My tasks"}</h3>
                  {items.map(task => <div key={task} className="flex gap-4 py-2 border-b border-line">
                    <button className="flex-1 text-left break-all" onClick={() => { setTaskInput(task); setIncludeContext(false); setAttach(false); }}>{task}</button>
                    {!group && <button className="text-muted" onClick={() => persist({ saved: workspace.saved.filter(t => t !== task) })}>Remove</button>}
                  </div>)}
                </section>
              ))}
              <div className="flex gap-4 flex-wrap mt-4 text-sky-400">
                <a download="workflows.json" href={"data:application/json;charset=utf-8," + encodeURIComponent(JSON.stringify(workspace.saved, null, 2))}>Export saved tasks</a>
                <label>Import JSON <input className="max-w-52" type="file" accept=".json" onChange={async e => {
                  const file = e.target.files?.[0];
                  e.target.value = "";
                  if (!file) return;
                  try {
                    if (file.size > 500000) throw new Error("File exceeds 500 KB.");
                    saveTasks(parseWorkflows(await file.text()));
                  } catch (err) { setErrorBanner(String(err)); }
                }} /></label>
              </div>
            </details>
            <details className="rounded-2xl border border-line p-4 text-sm">
              <summary className="cursor-pointer font-medium">Personal preferences</summary>
              <p className="my-3 text-muted">Saved locally. Use the checkbox above to share these notes with your model for one typed task. Keep secrets out.</p>
              <textarea aria-label="Personal preferences" rows={3} maxLength={800} placeholder="Prefer concise replies. Use British spelling."
                className="w-full rounded-lg bg-subtle p-3 select-text" value={workspace.context}
                onChange={e => { setIncludeContext(false); persist({ context: e.target.value }); }} />
              <button className="text-xs underline" onClick={() => { setIncludeContext(false); persist({ context: "" }); }}>Clear preferences</button>
            </details>

            {/* Interactive Safety Confirmation Banner */}
            {status?.phase === "awaiting_confirm" && status.confirm && (
              <div className="rounded-xl border border-amber-400/50 bg-amber-500/10 p-4 flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-start gap-3">
                  <ShieldAlert className="h-5 w-5 text-amber-400 shrink-0 mt-0.5" />
                  <div>
                    <div className="text-[13px] font-semibold text-ink">
                      Safety Gate Confirmation Required
                    </div>
                    <div className="text-[12px] text-muted mt-0.5">
                      Command:{" "}
                      <code className="font-mono text-ink bg-subtle px-1.5 py-0.5 rounded">
                        {status.confirm.raw}
                      </code>{" "}
                      - {status.confirm.reason}
                    </div>
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => api.agentConfirmStep(false)}
                    className="rounded-lg border border-line bg-surface px-3 py-1.5 text-[12px] font-medium hover:bg-subtle"
                  >
                    Deny
                  </button>
                  <button
                    type="button"
                    onClick={() => api.agentConfirmStep(true)}
                    className="rounded-lg bg-amber-400 hover:bg-amber-300 text-slate-950 px-3.5 py-1.5 text-[12px] font-semibold"
                  >
                    Approve Step
                  </button>
                </div>
              </div>
            )}

            {/* Paused Banner */}
            {status?.phase === "paused" && (
              <div className="rounded-xl border border-sky-400/40 bg-sky-500/10 p-4 flex items-center justify-between gap-3">
                <div className="flex items-center gap-2.5 text-[13px]">
                  <Pause className="h-4 w-4 text-sky-400" />
                  <span>{status.message}</span>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => api.agentResumeRun()}
                    className="rounded-lg bg-sky-500 text-slate-950 px-3 py-1.5 text-[12px] font-semibold"
                  >
                    Resume
                  </button>
                  <button
                    type="button"
                    onClick={() => api.agentStopRun()}
                    className="rounded-lg border border-line bg-surface px-3 py-1.5 text-[12px]"
                  >
                    Stop
                  </button>
                </div>
              </div>
            )}

            {/* Two-column Workspace: Action Stream + Live Screen/UIA Inspector */}
            <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
              {/* Action Timeline */}
              <div className="lg:col-span-7 rounded-2xl border border-line bg-surface p-4 flex flex-col min-h-[340px]">
                <div className="flex items-center justify-between mb-3">
                  <h2 className="text-[13px] font-semibold">Live Action Stream</h2>
                  {status && (
                    <span className="font-mono text-[11px] text-muted">
                      {status.phase.toUpperCase()} - {(status.elapsedMs / 1000).toFixed(1)}s
                    </span>
                  )}
                </div>

                {status?.isElevated && (
                  <div className="mb-3 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-300 flex items-center gap-2">
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                    <span>
                      {status.appExe} is running as Administrator. Windows UIPI blocks input injection into elevated windows unless OpenSkydive is also elevated.
                    </span>
                  </div>
                )}

                {status && (
                  <div className="mb-3 rounded-lg bg-subtle px-3 py-2 text-[12px] text-ink-soft">
                    {status.message}
                  </div>
                )}

                {steps.length === 0 ? (
                  <div className="flex-1 flex flex-col items-center justify-center text-center p-6 text-muted">
                    <Sparkles className="h-6 w-6 mb-2 opacity-40" />
                    <p className="text-[13px]">No actions streamed yet.</p>
                    <p className="text-[11px] mt-1 max-w-xs">
                      Run a task in Dry-Run first to see OpenSkydive's live companion overlay without clicking anything.
                    </p>
                  </div>
                ) : (
                  <div className="space-y-2 overflow-y-auto max-h-[320px] pr-1">
                    {steps.map((s) => (
                      <div
                        key={`${s.runId}-${s.stepIndex}`}
                        className="rounded-xl border border-line bg-subtle/40 px-3 py-2.5 text-[12px]"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <div className="flex items-center gap-2 min-w-0">
                            {s.status === "denied" || s.status === "error" ? (
                              <XCircle className="h-3.5 w-3.5 text-red-400 shrink-0" />
                            ) : (
                              <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400 shrink-0" />
                            )}
                            <span className="font-medium truncate">{s.label}</span>
                          </div>
                          <div className="flex items-center gap-1.5 shrink-0">
                            <span className="rounded bg-surface border border-line px-1.5 py-0.5 font-mono text-[10px] text-muted">
                              {s.status}
                            </span>
                            <span className="font-mono text-[10px] text-faint">
                              {s.captureMs}ms/{s.dispatchMs}ms
                            </span>
                          </div>
                        </div>
                        <div className="mt-1 flex items-center justify-between text-[11px] text-muted">
                          <code className="font-mono truncate">{s.raw}</code>
                          <span className="ml-2 shrink-0">
                            risk {(s.verdict.riskScore * 100).toFixed(0)}%
                          </span>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Windows Vision & UIA Inspector */}
              <div className="lg:col-span-5 rounded-2xl border border-line bg-surface p-4 flex flex-col min-h-[340px]">
                <div className="flex items-center justify-between mb-3">
                  <h2 className="text-[13px] font-semibold">Screen & Windows UIA</h2>
                  <button
                    type="button"
                    onClick={handleCapturePreview}
                    disabled={capturingPreview}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-subtle hover:bg-line/50 px-2.5 py-1 text-[11px] font-medium"
                  >
                    <Camera className="h-3.5 w-3.5" />
                    {capturingPreview ? "Capturing..." : "Snapshot"}
                  </button>
                </div>

                {preview ? (
                  <div className="space-y-3 flex-1 flex flex-col">
                    {preview.frame.jpegBase64 ? (
                      <img
                        src={`data:image/jpeg;base64,${preview.frame.jpegBase64}`}
                        alt="Captured Windows screen"
                        className="w-full aspect-video object-cover rounded-xl border border-line bg-black"
                      />
                    ) : (
                      <div className="w-full aspect-video rounded-xl border border-dashed border-line bg-subtle/40 flex items-center justify-center text-[11px] text-muted">
                        Screenshot preview (available in native Tauri runtime)
                      </div>
                    )}
                    <div className="grid grid-cols-2 gap-2 text-[11px]">
                      <div className="rounded-lg bg-subtle px-2.5 py-1.5">
                        <div className="text-muted">Window</div>
                        <div className="font-mono truncate">{preview.inspection.appExe}</div>
                      </div>
                      <div className="rounded-lg bg-subtle px-2.5 py-1.5">
                        <div className="text-muted">UIA Controls / Latency</div>
                        <div className="font-mono">
                          {preview.inspection.elements.length} ({preview.frame.captureMs}ms +{" "}
                          {preview.inspection.inspectMs}ms)
                        </div>
                      </div>
                    </div>
                    <div className="flex-1 overflow-y-auto max-h-[120px] space-y-1 pr-1">
                      {preview.inspection.elements.slice(0, 12).map((el, i) => (
                        <div
                          key={`${el.automationId}-${i}`}
                          className="flex items-center justify-between text-[11px] px-2 py-1 rounded bg-subtle/50"
                        >
                          <span className="truncate">
                            <span className="font-mono text-sky-400 mr-1.5">
                              {el.controlType}
                            </span>
                            {el.name || el.automationId}
                          </span>
                          <span className="font-mono text-faint ml-2 shrink-0">
                            ({el.centerNorm1000[0]}, {el.centerNorm1000[1]})
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                ) : (
                  <div className="flex-1 flex flex-col items-center justify-center text-center text-muted p-4">
                    <Camera className="h-6 w-6 mb-2 opacity-40" />
                    <p className="text-[12px]">Click Snapshot to verify Windows screen capture and UI Automation grounding.</p>
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {/* TAB 2: MODELS & PROVIDERS */}
        {tab === "models" && (
          <div className="max-w-4xl mx-auto space-y-5">
            <div>
              <h1 className="font-display text-[26px]">Models & Providers</h1>
              <p className="text-[13px] text-muted mt-0.5">
                Use any vision-capable model via a single <code className="font-mono">vendor:model</code> string - cloud or 100% local.
              </p>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {PROVIDER_PRESETS.map((p) => {
                const selected = settings.agent.modelSpec
                  .toLowerCase()
                  .startsWith(`${p.id}:`);
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() =>
                      saveAgentSettings({
                        modelSpec: p.spec,
                        baseUrl: p.baseUrl,
                        ...(p.id === "demo" ? { mode: "dry_run" as const } : {}),
                      })
                    }
                    className={`text-left rounded-xl border p-4 transition-all ${
                      selected
                        ? "border-sky-400/60 bg-sky-500/8"
                        : "border-line bg-surface hover:border-line-strong"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="text-[13px] font-semibold">{p.label}</span>
                      <span className="rounded-full bg-subtle px-2 py-0.5 font-mono text-[10px] text-sky-400">
                        {p.badge}
                      </span>
                    </div>
                    <div className="font-mono text-[11px] text-muted mt-1">{p.spec}</div>
                    <p className="text-[11px] text-faint mt-2">{p.hint}</p>
                  </button>
                );
              })}
            </div>

            <div className="rounded-2xl border border-line bg-surface p-5 space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <label className="block space-y-1.5">
                  <span className="text-[12px] font-medium">Vision model (vendor:model)</span>
                  <input
                    type="text"
                    value={settings.agent.modelSpec}
                    onChange={(e) => saveAgentSettings({ modelSpec: e.target.value })}
                    placeholder="openrouter:google/gemini-2.5-flash"
                    className="w-full rounded-lg border border-line bg-subtle px-3 py-2 font-mono text-[12px] select-text"
                  />
                </label>

                <label className="block space-y-1.5">
                  <span className="text-[12px] font-medium">API Key (stored locally in SQLite)</span>
                  <input
                    type="password"
                    value={settings.agent.apiKey}
                    onChange={(e) => saveAgentSettings({ apiKey: e.target.value })}
                    placeholder="sk-... / AIza... (not needed for Ollama or Demo)"
                    className="w-full rounded-lg border border-line bg-subtle px-3 py-2 font-mono text-[12px] select-text"
                  />
                </label>
              </div>

              <label className="block space-y-1.5">
                <span className="text-[12px] font-medium">
                  Server URL for OpenAI or compatible providers. Changing providers or URLs clears the saved key.
                </span>
                <input
                  type="text"
                  value={settings.agent.baseUrl}
                  onChange={(e) => saveAgentSettings({ baseUrl: e.target.value })}
                  placeholder="http://localhost:11434/v1"
                  className="w-full rounded-lg border border-line bg-subtle px-3 py-2 font-mono text-[12px] select-text"
                />
              </label>

              <div className="flex flex-wrap items-center gap-3 pt-1">
                <button
                  type="button"
                  onClick={handleTestProvider}
                  disabled={testingProvider}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 font-semibold px-3.5 py-2 text-[12px]"
                >
                  <Check className="h-3.5 w-3.5" />
                  {testingProvider ? "Testing..." : "Test Connection"}
                </button>
                {testResult && (
                  <span
                    className={`text-[12px] ${
                      testResult.ok ? "text-emerald-400" : "text-red-400"
                    }`}
                  >
                    {testResult.text}
                  </span>
                )}
              </div>
            </div>
          </div>
        )}

        {/* TAB 3: VOICE & AUDIO */}
        {tab === "voice" && (
          <div className="max-w-4xl mx-auto space-y-5">
            <div>
              <h1 className="font-display text-[26px]">Voice & Offline Speech Engine</h1>
              <p className="text-[13px] text-muted mt-0.5">
                Hold <code className="font-mono">{settings.shortcut}</code> anywhere on Windows to speak a task. Audio is transcribed locally via WASAPI + Parakeet/Whisper.
              </p>
            </div>

            <div className="rounded-2xl border border-line bg-surface p-5 space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-[13px] font-semibold">Route Voice Hotkey to OpenSkydive Agent</div>
                  <div className="text-[12px] text-muted">
                    When enabled, speaking via {settings.shortcut} launches an OpenSkydive screen task instead of pasting dictated text.
                  </div>
                </div>
                <input
                  type="checkbox"
                  checked={settings.agent.voiceToAgent}
                  onChange={(e) => saveAgentSettings({ voiceToAgent: e.target.checked })}
                  className="h-4 w-4 accent-sky-400"
                />
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-2 border-t border-line">
                <label className="block space-y-1.5">
                  <span className="text-[12px] font-medium">Windows Microphone (WASAPI)</span>
                  <select
                    value={settings.inputDevice}
                    onChange={async (e) => {
                      const saved = await api.updateSettings({
                        ...settings,
                        inputDevice: e.target.value,
                      });
                      onSettingsChanged(saved);
                    }}
                    className="w-full rounded-lg border border-line bg-subtle px-3 py-2 text-[12px]"
                  >
                    <option value="default">System Default Microphone</option>
                    {devices.map((d) => (
                      <option key={d.name} value={d.name}>
                        {d.name}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="block space-y-1.5">
                  <span className="text-[12px] font-medium">Global Shortcut</span>
                  <input
                    type="text"
                    value={settings.shortcut}
                    onChange={async (e) => {
                      const saved = await api.updateSettings({
                        ...settings,
                        shortcut: e.target.value,
                      });
                      onSettingsChanged(saved);
                    }}
                    className="w-full rounded-lg border border-line bg-subtle px-3 py-2 font-mono text-[12px] select-text"
                  />
                </label>
              </div>
            </div>

            <div className="rounded-2xl border border-line bg-surface p-5 space-y-3">
              <h2 className="text-[13px] font-semibold">Offline Local Speech Models</h2>
              <div className="space-y-2.5">
                {models.map((m) => (
                  <div
                    key={m.id}
                    className="flex items-center justify-between gap-3 rounded-xl border border-line bg-subtle/40 p-3.5"
                  >
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-[13px] font-semibold">{m.name}</span>
                        <span className="font-mono text-[10px] text-muted">
                          {m.diskSizeMb} MB - {m.engine}
                        </span>
                      </div>
                      <p className="text-[11px] text-muted mt-0.5">{m.description}</p>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      {m.installed ? (
                        <>
                          <button
                            type="button"
                            onClick={async () => {
                              const saved = await api.updateSettings({
                                ...settings,
                                activeModelId: m.id,
                              });
                              onSettingsChanged(saved);
                            }}
                            className={`rounded-lg px-3 py-1.5 text-[12px] font-medium ${
                              settings.activeModelId === m.id
                                ? "bg-emerald-500/20 text-emerald-400 border border-emerald-500/30"
                                : "border border-line bg-surface hover:bg-subtle"
                            }`}
                          >
                            {settings.activeModelId === m.id ? "Active" : "Use"}
                          </button>
                          <button
                            type="button"
                            onClick={async () => {
                              const next = await api.deleteModel(m.id);
                              onModelsChanged(next);
                            }}
                            className="p-1.5 rounded-lg border border-line text-muted hover:text-red-400"
                            title="Delete model files"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          disabled={downloadingId === m.id}
                          onClick={async () => {
                            setDownloadingId(m.id);
                            try {
                              await api.downloadModel(m.id);
                              onModelsChanged(await api.listModels());
                            } finally {
                              setDownloadingId(null);
                            }
                          }}
                          className="rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 px-3 py-1.5 text-[12px] font-semibold"
                        >
                          {downloadingId === m.id ? "Downloading..." : "Download"}
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}

        {/* TAB 4: SAFETY & HOOKS */}
        {tab === "safety" && (
          <div className="max-w-4xl mx-auto space-y-5">
            <div>
              <h1 className="font-display text-[26px]">Windows Safety Gate & Killswitch</h1>
              <p className="text-[13px] text-muted mt-0.5">
                Every streamed command passes deterministic Windows guardrails before touching `SendInput`.
              </p>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <div className="rounded-xl border border-line bg-surface p-4">
                <div className="text-[11px] font-mono text-emerald-400 uppercase">Active Hook</div>
                <div className="text-[14px] font-semibold mt-1">Double-Esc Killswitch</div>
                <p className="text-[11px] text-muted mt-1">
                  Win32 WH_KEYBOARD_LL detects two Esc presses within 850ms globally and halts immediately.
                </p>
              </div>
              <div className="rounded-xl border border-line bg-surface p-4">
                <div className="text-[11px] font-mono text-sky-400 uppercase">Active Hook</div>
                <div className="text-[14px] font-semibold mt-1">Auto-Pause on Touch</div>
                <p className="text-[11px] text-muted mt-1">
                  Physical mouse or keyboard input pauses Drive mode while ignoring OpenSkydive's own injected events.
                </p>
              </div>
              <div className="rounded-xl border border-line bg-surface p-4">
                <div className="text-[11px] font-mono text-violet-400 uppercase">Capture Shield</div>
                <div className="text-[14px] font-semibold mt-1">WDA_EXCLUDEFROMCAPTURE</div>
                <p className="text-[11px] text-muted mt-1">
                  OpenSkydive's overlays are excluded from screenshots, and UIA password values are never read.
                </p>
              </div>
            </div>

            <div className="rounded-2xl border border-line bg-surface p-5 space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <label className="block space-y-1.5">
                  <div className="flex justify-between text-[12px]">
                    <span className="font-medium">Confirmation Risk Threshold</span>
                    <span className="font-mono text-sky-400">
                      {Math.round(settings.agent.confirmThreshold * 100)}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0.2}
                    max={0.95}
                    step={0.05}
                    value={settings.agent.confirmThreshold}
                    onChange={(e) =>
                      saveAgentSettings({ confirmThreshold: Number(e.target.value) })
                    }
                    className="w-full accent-sky-400"
                  />
                </label>

                <label className="block space-y-1.5">
                  <div className="flex justify-between text-[12px]">
                    <span className="font-medium">Max Turns per Task</span>
                    <span className="font-mono text-sky-400">{settings.agent.maxTurns}</span>
                  </div>
                  <input
                    type="range"
                    min={1}
                    max={20}
                    step={1}
                    value={settings.agent.maxTurns}
                    onChange={(e) => saveAgentSettings({ maxTurns: Number(e.target.value) })}
                    className="w-full accent-sky-400"
                  />
                </label>
              </div>

              <div className="pt-3 border-t border-line space-y-2">
                <div className="text-[12px] font-medium">
                  Sensitive Windows Apps (always require confirmation before typing or shortcuts)
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {settings.agent.sensitiveApps.map((appName) => (
                    <span
                      key={appName}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-subtle px-2.5 py-1 font-mono text-[11px]"
                    >
                      {appName}
                      <button
                        type="button"
                        onClick={() =>
                          saveAgentSettings({
                            sensitiveApps: settings.agent.sensitiveApps.filter(
                              (x) => x !== appName,
                            ),
                          })
                        }
                        className="text-muted hover:text-red-400"
                      >
                        x
                      </button>
                    </span>
                  ))}
                </div>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const cleaned = newSensitiveApp.trim().toLowerCase();
                    if (!cleaned || settings.agent.sensitiveApps.includes(cleaned)) return;
                    saveAgentSettings({
                      sensitiveApps: [...settings.agent.sensitiveApps, cleaned],
                    });
                    setNewSensitiveApp("");
                  }}
                  className="flex gap-2 pt-1"
                >
                  <input
                    type="text"
                    value={newSensitiveApp}
                    onChange={(e) => setNewSensitiveApp(e.target.value)}
                    placeholder="Add process name (e.g. bankapp.exe)"
                    className="flex-1 rounded-lg border border-line bg-subtle px-3 py-1.5 font-mono text-[12px] select-text"
                  />
                  <button
                    type="submit"
                    className="rounded-lg border border-line bg-surface hover:bg-subtle px-3 py-1.5 text-[12px] font-medium"
                  >
                    Add
                  </button>
                </form>
              </div>
            </div>
          </div>
        )}

        {/* TAB 5: RUN HISTORY */}
        {tab === "history" && (
          <div className="max-w-4xl mx-auto space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h1 className="font-display text-[26px]">Run History</h1>
                <p className="text-[13px] text-muted mt-0.5">
                  Local SQLite audit log of every OpenSkydive task.
                </p>
              </div>
              {(runs.length > 0 || snapshots.length > 0) && (
                <button
                  type="button"
                  onClick={async () => {
                    if (!window.confirm("Delete all run history and saved screenshots?")) return;
                    storeSnapshots([]);
                    await api.agentClearRuns();
                    setRuns([]);
                  }}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-surface hover:bg-subtle px-3 py-1.5 text-[12px] text-muted hover:text-red-400"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Clear History
                </button>
              )}
            </div>

            {runs.length === 0 ? (
              <div className="rounded-2xl border border-line bg-surface p-10 text-center text-muted text-[13px]">
                No runs recorded yet. Start a Dry-Run task in Mission Control.
              </div>
            ) : (
              <div className="space-y-2.5">
                {runs.map((r) => (
                  <div
                    key={r.id}
                    className="rounded-xl border border-line bg-surface p-4 flex items-start justify-between gap-4"
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-[13px] font-semibold">{r.task}</span>
                        <span className="rounded bg-subtle px-1.5 py-0.5 font-mono text-[10px] text-sky-400">
                          {r.mode}
                        </span>
                        <span className="rounded bg-subtle px-1.5 py-0.5 font-mono text-[10px] text-muted">
                          {r.status}
                        </span>
                      </div>
                      <p className="text-[12px] text-muted mt-1">{r.summary}</p>
                      {snapshots.filter(item => item.id === r.id).map(item => (
                        <details key={item.id} className="mt-2 text-xs">
                          <summary className="cursor-pointer">Before this run · local screenshot</summary>
                          <img loading="lazy" alt="Screen before this task" className="my-3 max-w-full rounded-lg" src={"data:image/jpeg;base64," + item.jpeg} />
                          <button onClick={() => storeSnapshots(snapshots.filter(s => s.id !== r.id))}>Remove screenshot</button>
                        </details>
                      ))}
                      <div className="text-[11px] font-mono text-faint mt-1.5">
                        {r.modelSpec} - {r.stepsCount} step(s) - {(r.durationMs / 1000).toFixed(1)}s -{" "}
                        {r.appExe || "desktop"}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        setIncludeContext(false);
                        setAttach(false);
                        setTaskInput(r.task);
                        setTab("console");
                      }}
                      className="shrink-0 rounded-lg border border-line bg-subtle hover:bg-line/50 px-3 py-1.5 text-[12px] font-medium"
                    >
                      Load
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </main>
    </div>
  );
}
