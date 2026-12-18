/**
 * Turns raw voice errors (runtime output, device errors) into a short title and
 * one next step that fit the 260px overlay. Diagnostics keeps the raw text.
 */
export interface VoiceProblem {
  title: string;
  hint: string;
}

const RULES: Array<[RegExp, VoiceProblem]> = [
  [/dictation is off in (.+)/i, { title: "Voice is off here", hint: "Turn it on for this app in Voice & Hotkey" }],
  [/no microphone|input device detected|microphone access|access is denied|0x80070005/i,
    { title: "No microphone found", hint: "Plug one in or allow mic access" }],
  [/microphone error|audio (capture|stop|resampling)|failed to (spawn audio|receive captured|read default input)|sample format|recording did not start/i,
    { title: "Microphone problem", hint: "Pick another microphone in Voice & Hotkey" }],
  [/runtime.*missing|could not start .*runtime|antivirus|quarantine|runner failed|sherpa-onnx|whisper-cli|\.dll/i,
    { title: "Speech engine failed", hint: "Repair it in Voice & Hotkey, or reinstall" }],
  [/weights are not downloaded|not downloaded yet|model.*(missing|not found)/i,
    { title: "Speech model needed", hint: "Download it in Voice & Hotkey" }],
  [/byok|api key is empty|\b40[13]\b|unauthori[sz]ed/i,
    { title: "Speech service sign-in failed", hint: "Check the key in Voice & Hotkey" }],
  [/\btimed? ?out\b|\bnetwork\b|connection (refused|reset|failed|interrupted)|\bdns\b|you are offline|no internet/i,
    { title: "Speech service unreachable", hint: "Check your connection and try again" }],
  [/no words detected|returned no transcript/i, { title: "Didn't catch that", hint: "Speak after the chime, then pause" }],
  [/nothing to paste/i, { title: "Nothing to paste yet", hint: "Speak first, then paste" }],
  [/voice draft/i, { title: "Couldn't open your draft", hint: "Open OpenSkydive and try again" }],
];

export function voiceProblem(message?: string | null): VoiceProblem {
  const raw = (message ?? "").trim();
  for (const [pattern, problem] of RULES) {
    const match = raw.match(pattern);
    if (match) {
      return problem.title === "Voice is off here" && match[1]
        ? { title: `Voice is off in ${match[1]}`, hint: problem.hint }
        : problem;
    }
  }
  // Unknown: show the first sentence only, never a stack of runtime output.
  const first = raw.split(/(?<=[.!?])\s|\n/)[0]?.slice(0, 60) ?? "";
  return { title: first || "Voice command failed", hint: "Details are in Diagnostics" };
}
