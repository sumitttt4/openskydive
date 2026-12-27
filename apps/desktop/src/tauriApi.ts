import type {
  AgentRunRecord,
  AgentRunRequest,
  AppSettings,
  AudioDeviceInfo,
  CapturePreviewPayload,
  ModelDescriptor,
  ProviderConfig,
  UpdateInfo,
  WindowTargetInfo,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

/** A natural talk-back voice that runs on this PC (see talk_voices.rs). */
export interface TalkVoice {
  id: string;
  name: string;
  language: string;
  description: string;
  diskSizeMb: number;
  installed: boolean;
  runtimeReady: boolean;
}

const voiceSeed = (id: string, name: string, language: string, description: string): TalkVoice =>
  ({ id, name, language, description, diskSizeMb: 61, installed: false, runtimeReady: true });
let previewVoices: TalkVoice[] = [
  voiceSeed("voice-en-us-amy", "Amy", "English (US)", "Warm, clear female voice. A good default."),
  voiceSeed("voice-en-us-ryan", "Ryan", "English (US)", "Calm male voice."),
  voiceSeed("voice-en-us-lessac", "Lessac", "English (US)", "Expressive female voice."),
  voiceSeed("voice-en-gb-alba", "Alba", "English (UK)", "Soft Scottish English female voice."),
  voiceSeed("voice-hi-in-priyamvada", "Priyamvada", "Hindi", "Female Hindi voice."),
  voiceSeed("voice-hi-in-pratham", "Pratham", "Hindi", "Male Hindi voice."),
  voiceSeed("voice-es-es-davefx", "Dave", "Spanish (Spain)", "Male voice."),
  voiceSeed("voice-es-mx-ald", "Ald", "Spanish (Mexico)", "Male voice."),
  voiceSeed("voice-fr-fr-siwis", "Siwis", "French", "Female voice."),
  voiceSeed("voice-de-de-thorsten", "Thorsten", "German", "Male voice."),
  voiceSeed("voice-it-it-paola", "Paola", "Italian", "Female voice."),
  voiceSeed("voice-pt-br-faber", "Faber", "Portuguese (Brazil)", "Male voice."),
  voiceSeed("voice-pl-pl-darkman", "Darkman", "Polish", "Male voice."),
  voiceSeed("voice-vi-vn-vais1000", "Vais", "Vietnamese", "Female voice."),
];

export async function listenEvent<T>(
  event: string,
  handler: (payload: T) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const { listen } = await import("@tauri-apps/api/event");
  const unlisten = await listen<T>(event, (ev) => handler(ev.payload));
  return unlisten;
}

// ---------- Browser preview fallback state (used in Vite dev/test outside Tauri) ----------

let previewSettings: AppSettings = {
  shortcut: "Alt+Space",
  triggerMode: "press_to_toggle",
  activeModelId: "parakeet-tdt-v3",
  cleanupMode: "light",
  inputDevice: "default",
  language: "en",
  restoreClipboard: true,
  showCapsulePartials: true,
  overlayStyle: "notch",
  overlayTheme: "dark",
  appTheme: "dark",
  accentColor: "#38BDF8",
  pet: "",
  petImage: "",
  launchAtLogin: false,
  launchMinimized: false,
  onboardingCompleted: true,
  cancelWithEscape: true,
  pasteLastShortcut: "",
  silenceAutoStopMs: 0,
  maxRecordingSecs: 300,
  soundCues: true,
  soundVolume: 40,
  addTrailingSpace: false,
  numbersAsDigits: false,
  spokenEmoji: false,
  translateToEnglish: false,
  appBehaviors: [],
  saveHistory: true,
  historyRetentionDays: 0,
  overlayMonitor: "cursor",
  overlayOffset: 0,
  overlayOpacity: 100,
  overlayHoldMs: 900,
  checkForUpdates: true,
  routines: [],
  wakeWord: false,
  ollamaUrl: "http://localhost:11434",
  ollamaModel: "qwen2.5vl:7b",
  byok: {
    enabled: false,
    provider: "openai",
    endpoint: "https://api.openai.com/v1/audio/transcriptions",
    apiKey: "",
    model: "whisper-1",
    language: "en",
  },
  agent: {
    mode: "dry_run",
    modelSpec: "demo:scripted",
    apiKey: "",
    baseUrl: "http://localhost:11434/v1",
    maxTurns: 8,
    confirmThreshold: 0.65,
    voiceToAgent: true,
    sensitiveApps: [
      "powershell.exe",
      "pwsh.exe",
      "cmd.exe",
      "windowsterminal.exe",
      "regedit.exe",
      "keepass.exe",
      "1password.exe",
      "bitwarden.exe",
    ],
  },
};

let previewModels: ModelDescriptor[] = [
  {
    id: "parakeet-tdt-v3",
    name: "Parakeet TDT v3 (INT8)",
    engine: "sherpa-onnx",
    description: "Ultra-fast local speech recognition for instant hands-free Windows voice commands.",
    diskSizeMb: 640,
    ramUsageMb: 850,
    languages: "25 languages",
    streamingPartials: true,
    recommended: true,
    downloadUrl: "",
    fileName: "parakeet-tdt-v3/encoder.int8.onnx",
    installed: true,
    runtimeReady: true,
  },
  {
    id: "whisper-large-v3-turbo",
    name: "Whisper Large v3 Turbo (Q5_0)",
    engine: "whisper-rs",
    description: "Multilingual local voice model with GPU acceleration.",
    diskSizeMb: 574,
    ramUsageMb: 1100,
    languages: "99 languages",
    streamingPartials: false,
    recommended: false,
    downloadUrl: "",
    fileName: "whisper-large-v3-turbo.bin",
    installed: false,
    runtimeReady: true,
  },
];

let previewRuns: AgentRunRecord[] = [
  {
    id: "run-demo-1",
    createdAt: new Date(Date.now() - 8 * 60_000).toISOString(),
    task: "Open Chrome and search for Rust Tauri v2 docs",
    mode: "dry_run",
    modelSpec: "openrouter:google/gemini-2.5-flash",
    status: "completed",
    summary: "Dry-run complete: previewed 4 steps with zero OS mutations.",
    stepsCount: 4,
    durationMs: 2410,
    appExe: "chrome.exe",
  },
];

export const api = {
  async getSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) return tauriInvoke("get_settings");
    return structuredClone(previewSettings);
  },

  async updateSettings(settings: AppSettings): Promise<AppSettings> {
    if (isTauriRuntime()) return tauriInvoke("update_settings", { settings });
    previewSettings = structuredClone(settings);
    return structuredClone(previewSettings);
  },

  async openClaudeTerminal():Promise<void> {
    if(!isTauriRuntime()) throw new Error("Open the Windows app to launch Claude Code.");
    return tauriInvoke("open_claude_terminal");
  },

  async openCodeModels(): Promise<string[]> {
    if (!isTauriRuntime()) throw new Error("Open the Windows app to connect OpenCode.");
    return tauriInvoke("opencode_models");
  },

  async listModels(): Promise<ModelDescriptor[]> {
    if (isTauriRuntime()) return tauriInvoke("list_models");
    return structuredClone(previewModels);
  },

  async downloadModel(modelId: string): Promise<ModelDescriptor> {
    if (isTauriRuntime()) return tauriInvoke("download_model", { modelId });
    previewModels = previewModels.map((m) => (m.id === modelId ? { ...m, installed: true } : m));
    return previewModels.find((m) => m.id === modelId)!;
  },

  async cancelModelDownload(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("cancel_model_download");
  },

  async repairModel(modelId: string): Promise<ModelDescriptor> {
    if (isTauriRuntime()) return tauriInvoke("repair_model", { modelId });
    previewModels = previewModels.map((m) => (m.id === modelId ? { ...m, installed: true } : m));
    return previewModels.find((m) => m.id === modelId)!;
  },

  async testSpeechModel(modelId: string): Promise<number> {
    if (isTauriRuntime()) return tauriInvoke("test_speech_model", { modelId });
    return 42;
  },

  async deleteModel(modelId: string): Promise<ModelDescriptor[]> {
    if (isTauriRuntime()) return tauriInvoke("delete_model", { modelId });
    previewModels = previewModels.map((m) => (m.id === modelId ? { ...m, installed: false } : m));
    return structuredClone(previewModels);
  },

  async listVoices(): Promise<TalkVoice[]> {
    if (isTauriRuntime()) return tauriInvoke("list_voices");
    return structuredClone(previewVoices);
  },

  async downloadVoice(voiceId: string): Promise<TalkVoice[]> {
    if (isTauriRuntime()) return tauriInvoke("download_voice", { voiceId });
    previewVoices = previewVoices.map((v) => (v.id === voiceId ? { ...v, installed: true } : v));
    return structuredClone(previewVoices);
  },

  async deleteVoice(voiceId: string): Promise<TalkVoice[]> {
    if (isTauriRuntime()) return tauriInvoke("delete_voice", { voiceId });
    previewVoices = previewVoices.map((v) => (v.id === voiceId ? { ...v, installed: false } : v));
    return structuredClone(previewVoices);
  },

  async speakWith(text: string, voice: string | null): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("speak_local_reply", { text, voice });
  },

  async listInputDevices(): Promise<AudioDeviceInfo[]> {
    if (isTauriRuntime()) return tauriInvoke("list_input_devices");
    return [{ name: "Default Windows Microphone (WASAPI)", isDefault: true }];
  },

  async startManualRecording(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("start_manual_recording");
  },

  /** Throws away the recording, or the words being worked out. */
  async cancelVoice(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("cancel_voice");
  },

  async stopManualRecording(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("stop_manual_recording");
  },

  async dashboardReady():Promise<void> {
    if(isTauriRuntime())return tauriInvoke("dashboard_ready");
  },

  async diagnosticsReport():Promise<string> {
    if(!isTauriRuntime())throw new Error("Windows required");
    return tauriInvoke("diagnostics_report");
  },

  async startMicTest(device?: string): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("start_mic_test", { device });
  },

  async stopMicTest(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("stop_mic_test");
  },

  async previewOverlay(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("preview_overlay");
  },

  async checkForUpdate(): Promise<UpdateInfo | null> {
    if (isTauriRuntime()) return tauriInvoke("check_for_update");
    return null;
  },

  // ---------- OpenSkydive Windows Agent APIs ----------

  async teamPlan(model:string,goal:string):Promise<string[]> {
    if (!isTauriRuntime()) throw new Error("Use the Windows app to plan with a CLI provider.");
    return tauriInvoke("team_plan",{model,goal});
  },

  async agentStartRun(request: AgentRunRequest, team=false): Promise<string> {
    if (isTauriRuntime()) return tauriInvoke("agent_start_run", { request, team });
    if (team) throw new Error("Team tasks require Windows.");
    const id = `run-${Date.now()}`;
    previewRuns = [
      {
        id,
        createdAt: new Date().toISOString(),
        task: request.task,
        mode: request.mode,
        modelSpec: request.provider.modelSpec,
        status: "completed",
        summary: `Preview run completed for "${request.task}"`,
        stepsCount: 3,
        durationMs: 1120,
        appExe: "explorer.exe",
      },
      ...previewRuns,
    ];
    return id;
  },

  async agentStopRun(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("agent_stop_run");
  },

  async agentResumeRun(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("agent_resume_run");
  },

  async agentConfirmStep(approved: boolean, runId:string, stepIndex:number, hello:boolean): Promise<boolean> {
    if (isTauriRuntime()) return tauriInvoke("agent_confirm_step", { approved, runId, stepIndex, hello });
    return true;
  },

  async agentListWindows(): Promise<WindowTargetInfo[]> {
    if (isTauriRuntime()) return tauriInvoke("agent_list_windows");
    return [
      {
        hwnd: 1001, pid: 42,
        title: "Microsoft Edge - OpenSkydive",
        appExe: "msedge.exe",
        rect: { x: 0, y: 0, width: 1920, height: 1080 },
      },
      {
        hwnd: 1002,
        title: "Visual Studio Code",
        appExe: "code.exe",
        rect: { x: 80, y: 40, width: 1600, height: 960 },
      },
    ];
  },

  async agentPrewarmSpeculative(partial: string): Promise<void> {
    if (isTauriRuntime() && partial.trim().length >= 4) {
      await tauriInvoke<void>("agent_prewarm_speculative", { partial }).catch(() => {});
    }
  },

  async agentCapturePreview(targetHwnd?: number | null): Promise<CapturePreviewPayload> {
    if (isTauriRuntime()) return tauriInvoke("agent_capture_preview", { targetHwnd: targetHwnd ?? null });
    return {
      frame: {
        width: 1280,
        height: 720,
        captureRect: { x: 0, y: 0, width: 1920, height: 1080 },
        virtualDesktop: { x: 0, y: 0, width: 1920, height: 1080 },
        jpegBase64: "",
        timestampMs: Date.now(),
        changeScore: 1,
        captureMs: 18,
        windowTitle: "Preview Desktop",
        appExe: "explorer.exe",
        targetHwnd: targetHwnd ?? null,
      },
      inspection: {
        hwnd: targetHwnd ?? 1001,
        appExe: "msedge.exe",
        title: "Preview Desktop",
        isElevated: false,
        inspectMs: 14,
        elements: [
          {
            name: "Address and search bar",
            controlType: "Edit",
            automationId: "view_1022",
            rect: { x: 220, y: 48, width: 840, height: 34 },
            centerNorm1000: [330, 60],
            enabled: true,
            isPassword: false,
          },
          {
            name: "New tab",
            controlType: "Button",
            automationId: "new_tab",
            rect: { x: 260, y: 10, width: 32, height: 32 },
            centerNorm1000: [145, 24],
            enabled: true,
            isPassword: false,
          },
        ],
      },
    };
  },

  installedAgents(){return tauriInvoke<string[]>("installed_agents");},
  antigravityLogin(){return tauriInvoke<void>("antigravity_login");},
  codexLogin(){return tauriInvoke<void>("codex_login");},
  takeTemplate(){ return tauriInvoke<string|null>("take_template"); },
  async signIn(provider: string, previous: string|undefined, manual:boolean, show:(url:string)=>void) {
    const {Channel,invoke}=await import("@tauri-apps/api/core");
    const link=new Channel<string>();
    link.onmessage=show;
    return invoke<string>("provider_sign_in", {provider, previous: previous ?? null,manual,link});
  },
  cancelSignIn() { return tauriInvoke<void>("provider_cancel"); },
  forgetSignIn(id: string) { return tauriInvoke<void>("provider_forget", {id}); },
  providerCatalog(provider: string, id = "") {
    return tauriInvoke<{id:string;label:string}[]>("provider_catalog", {provider,id});
  },
  geminiKeyPage() { return tauriInvoke<void>("gemini_key_page"); },
  manageUsage() { return tauriInvoke<void>("chatgpt_usage"); },

  async agentTestProvider(config: ProviderConfig): Promise<string> {
    if (isTauriRuntime()) return tauriInvoke("agent_test_provider", { config });
    return "Preview only. Open the desktop app to check this provider.";
  },

  async agentListRuns(limit = 50): Promise<AgentRunRecord[]> {
    if (isTauriRuntime()) return tauriInvoke("agent_list_runs", { limit });
    return structuredClone(previewRuns);
  },

  async agentClearRuns(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("agent_clear_runs");
    previewRuns = [];
  },
};

