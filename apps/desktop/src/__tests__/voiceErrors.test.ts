import { describe, expect, it } from "vitest";
import { voiceProblem } from "../voiceErrors";

describe("voice error messages", () => {
  it("never shows runtime output in the overlay", () => {
    const dump = "Parakeet local runner failed: OfflineRecognizerConfig(feat_config=FeatureExtractorConfig(sampling_rate=16000...))\n/project/sherpa-onnx/csrc/offline-stream.cc:Run:123 error";
    expect(voiceProblem("Speech runtime (sherpa-onnx) is missing. Reinstall OpenSkydive, or place sherpa-onnx-offline.exe and its DLLs in C:\\Users\\me\\AppData\\models\\sherpa-onnx.").title).toBe("Speech engine failed");
    expect(voiceProblem(dump)).toEqual({ title: "Speech engine failed", hint: "Repair it in Voice & Hotkey, or reinstall" });
  });

  it("maps device, model and service problems to one next step", () => {
    expect(voiceProblem("Microphone error: No microphone input device detected. Connect a microphone").title).toBe("No microphone found");
    expect(voiceProblem("Microphone error: Unsupported audio sample format: U8").title).toBe("Microphone problem");
    expect(voiceProblem("Whisper weights are not downloaded yet. Open Dashboard -> Models").title).toBe("Speech model needed");
    expect(voiceProblem("BYOK API key is empty. Configure it in Settings.").title).toBe("Speech service sign-in failed");
    expect(voiceProblem("No words detected. Check the microphone in Voice & Hotkey.").title).toBe("Didn't catch that");
    expect(voiceProblem("Dictation is off in Notepad").title).toBe("Voice is off in Notepad");
  });

  it("shortens unknown errors to one sentence", () => {
    const p = voiceProblem("Something odd happened. Here is a very long explanation that should not appear.");
    expect(p.title).toBe("Something odd happened.");
    expect(voiceProblem("").title).toBe("Voice command failed");
  });
});
