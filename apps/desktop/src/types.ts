export type CleanupMode = "none" | "light" | "medium";

export type AppToneStyle = "very_casual" | "casual" | "work" | "email";

export type ShortcutTriggerMode = "hold_to_talk" | "press_to_toggle";

export type OverlayStyle = "capsule" | "notch";

export type OverlayTheme = "dark" | "light";

export type AppTheme = "system" | "light" | "dark";

export type OverlayMonitor = "cursor" | "primary";

export type AgentMode = "dry_run" | "guide" | "drive" | "target_app";

export type SafetyAction = "allow" | "confirm" | "deny";

export interface AppBehavior {
  appExe: string;
  disabled: boolean;
  pressEnter: boolean;
  typeText: boolean;
  skipHistory: boolean;
  language: string;
}

export interface ByokConfig {
  enabled: boolean;
  provider: "openai" | "sarvam" | "smallest";
  endpoint: string;
  apiKey: string;
  model: string;
  language: string;
}

export interface AgentSettings {
  mode: AgentMode;
  modelSpec: string;
  apiKey: string;
  baseUrl: string;
  maxTurns: number;
  confirmThreshold: number;
  voiceToAgent: boolean;
  sensitiveApps: string[];
}

export interface Routine { phrase: string; steps: string[] }

export interface AppSettings {
  shortcut: string;
  triggerMode: ShortcutTriggerMode;
  triggerModeChosen?: boolean;
  activeModelId: string;
  cleanupMode: CleanupMode;
  inputDevice: string;
  language: string;
  restoreClipboard: boolean;
  showCapsulePartials: boolean;
  overlayStyle: OverlayStyle;
  overlayTheme: OverlayTheme;
  appTheme: AppTheme;
  accentColor: string;
  pet: string;
  petImage: string;
  launchAtLogin: boolean;
  launchMinimized: boolean;
  onboardingCompleted: boolean;
  cancelWithEscape: boolean;
  pasteLastShortcut: string;
  silenceAutoStopMs: number;
  maxRecordingSecs: number;
  soundCues: boolean;
  soundVolume: number;
  addTrailingSpace: boolean;
  numbersAsDigits: boolean;
  spokenEmoji: boolean;
  translateToEnglish: boolean;
  appBehaviors: AppBehavior[];
  saveHistory: boolean;
  historyRetentionDays: number;
  overlayMonitor: OverlayMonitor;
  overlayOffset: number;
  overlayOpacity: number;
  overlayHoldMs: number;
  checkForUpdates: boolean;
  routines: Routine[];
  wakeWord: boolean;
  ollamaUrl: string;
  ollamaModel: string;
  byok: ByokConfig;
  agent: AgentSettings;
}

export interface ProviderConfig {
  modelSpec: string;
  apiKey: string;
  baseUrl: string;
}

export interface SafetyConfig {
  confirmThreshold: number;
  sensitiveApps: string[];
}

export interface AgentRunRequest {
  voiceHwnd?: number;
  resumeId?: string;
  background?: WindowTargetInfo;
  task: string;
  mode: AgentMode;
  provider: ProviderConfig;
  targetHwnd?: number | null;
  maxTurns?: number | null;
  safety?: SafetyConfig | null;
}

export interface SafetyVerdict {
  action: SafetyAction;
  reason: string;
  riskScore: number;
  rule: string;
}

export interface AgentStepEvent {
  runId: string;
  stepIndex: number;
  turn: number;
  raw: string;
  label: string;
  verdict: SafetyVerdict;
  status: "previewed" | "executed" | "awaiting_confirm" | "denied" | "skipped" | "error";
  detail: string;
  normPoint?: [number, number] | null;
  captureMs: number;
  dispatchMs: number;
  timestamp: string;
}

export interface ConfirmPromptPayload {
  runId: string;
  stepIndex: number;
  commandLabel: string;
  raw: string;
  reason: string;
  riskScore: number;
}

export interface AgentStatusEvent {
  runId: string;
  phase:
    | "idle"
    | "capturing"
    | "planning"
    | "acting"
    | "awaiting_confirm"
    | "paused"
    | "completed"
    | "killed"
    | "error";
  task: string;
  mode: AgentMode;
  modelSpec: string;
  turn: number;
  maxTurns: number;
  message: string;
  appExe: string;
  isElevated: boolean;
  elapsedMs: number;
  confirm?: ConfirmPromptPayload | null;
}

export interface StageOverlayEvent {
  visible: boolean;
  mode: AgentMode;
  phase: string;
  pointerNorm?: [number, number] | null;
  highlightLabel?: string | null;
  statusText: string;
  recentTrail: [number, number][];
}

export interface ScreenRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WindowTargetInfo {
  pid?: number;
  hwnd: number;
  title: string;
  appExe: string;
  rect: ScreenRect;
}

export interface UiElementSummary {
  name: string;
  controlType: string;
  automationId: string;
  rect: ScreenRect;
  centerNorm1000: [number, number];
  enabled: boolean;
  isPassword: boolean;
}

export interface WindowInspection {
  hwnd: number;
  appExe: string;
  title: string;
  isElevated: boolean;
  elements: UiElementSummary[];
  inspectMs: number;
}

export interface CapturedFrame {
  width: number;
  height: number;
  captureRect: ScreenRect;
  virtualDesktop: ScreenRect;
  jpegBase64: string;
  timestampMs: number;
  changeScore: number;
  captureMs: number;
  windowTitle: string;
  appExe: string;
  targetHwnd?: number | null;
}

export interface CapturePreviewPayload {
  frame: CapturedFrame;
  inspection: WindowInspection;
}

export interface PerformanceMetrics {
  runId: string;
  strategy: string;
  intentRoutingMs: number;
  screenCaptureMs: number;
  accessibilityMs: number;
  providerFirstTokenMs: number;
  executionMs: number;
  verificationMs: number;
  totalMs: number;
  modelTurns: number;
}

export interface AgentRunRecord {
  resumable?: boolean;
  id: string;
  createdAt: string;
  task: string;
  mode: AgentMode;
  modelSpec: string;
  status: string;
  summary: string;
  stepsCount: number;
  durationMs: number;
  appExe: string;
}

export interface TranscriptRecord {
  id: string;
  createdAt: string;
  rawText: string;
  cleanedText: string;
  appExe: string;
  style: AppToneStyle;
  modelId: string;
  cleanupMode: CleanupMode;
  durationMs: number;
  wordCount: number;
  wordsCleaned: number;
  wpm: number;
}

export interface VocabularyEntry {
  id: string;
  spoken: string;
  replacement: string;
  caseSensitive: boolean;
}

export interface AppStyleRule {
  appExe: string;
  displayName: string;
  style: AppToneStyle;
}

export interface InsightsSummary {
  totalWords: number;
  averageWpm: number;
  wordsCleaned: number;
  streakDays: number;
  totalDictations: number;
  minutesSaved: number;
}

export interface ModelDescriptor {
  id: string;
  name: string;
  engine: string;
  description: string;
  diskSizeMb: number;
  ramUsageMb: number;
  languages: string;
  streamingPartials: boolean;
  recommended: boolean;
  downloadUrl: string;
  fileName: string;
  installed: boolean;
  runtimeReady?: boolean;
}

export interface DownloadProgressEvent {
  modelId: string;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  status: string;
}

export interface AudioDeviceInfo {
  name: string;
  isDefault: boolean;
}

export interface RmsPayload {
  rms: number;
  peak: number;
  bars: number[];
  elapsedMs: number;
}

export interface DictationStatusPayload {
  phase: "idle" | "listening" | "transcribing" | "pasted" | "copied" | "error";
  partialText: string;
  message?: string | null;
  appExe?: string | null;
  style?: AppToneStyle | null;
}

export interface CleanupResult {
  rawText: string;
  cleanedText: string;
  wordsRemoved: number;
  usedOllama: boolean;
}

export interface MeetingSegment {
  speaker: "Me" | "Them";
  timestamp: string;
  text: string;
}

export interface MeetingNoteRecord {
  id: string;
  createdAt: string;
  title: string;
  durationMs: number;
  segments: MeetingSegment[];
  summary: string;
}

export interface UpdateInfo {
  installable?: boolean;
  current: string;
  latest: string;
  url: string;
  notes: string;
}
