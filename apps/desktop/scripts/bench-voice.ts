// 20-repetition local voice gate & command classification benchmark.
// Measures real SpeechGate frame processing P50/P95 latency and pass/fail counts
// across quiet commands, 400 ms mid-utterance pauses, sustained fan noise, and
// rapid navigation commands. Failures are never excluded from overall totals.
import { performance } from "node:perf_hooks";
import { SpeechGate, classify } from "../src/live";

const FRAME = 320; // 20 ms at 16 kHz mono
const REPS = 20;

function makeTone(amplitude: number, phaseOffset = 0): Float32Array {
  const out = new Float32Array(FRAME);
  for (let i = 0; i < FRAME; i++) {
    out[i] = Math.sin((i + phaseOffset) * 0.23) * amplitude;
  }
  return out;
}

const silence = new Float32Array(FRAME);
const fanNoise = makeTone(0.018);
const speechLoud = makeTone(0.16);
const speechSoft = makeTone(0.011);
const roomFloor = makeTone(0.003);

interface ScenarioResult {
  name: string;
  passed: number;
  failed: number;
  p50Ms: number;
  p95Ms: number;
}

function percentile(sorted: number[], p: number): number {
  const idx = Math.min(sorted.length - 1, Math.floor((sorted.length * p) / 100));
  return Number(sorted[idx].toFixed(3));
}

function runScenario(name: string, fn: () => boolean): ScenarioResult {
  const times: number[] = [];
  let passed = 0;
  let failed = 0;
  for (let r = 0; r < REPS; r++) {
    const t0 = performance.now();
    const ok = fn();
    times.push(performance.now() - t0);
    if (ok) passed++;
    else failed++;
  }
  times.sort((a, b) => a - b);
  return {
    name,
    passed,
    failed,
    p50Ms: percentile(times, 50),
    p95Ms: percentile(times, 95),
  };
}

const results: ScenarioResult[] = [
  runScenario("quiet-short-command", () => {
    const gate = new SpeechGate(10);
    for (let i = 0; i < 30; i++) gate.push(roomFloor);
    let clips = 0;
    for (let i = 0; i < 12; i++) if (gate.push(speechLoud)) clips++;
    for (let i = 0; i < 12; i++) if (gate.push(silence)) clips++;
    return clips === 1 && classify("Open Chrome") === "conversation" && classify("Stop task") === "interrupt";
  }),
  runScenario("400ms-natural-pause-preserved", () => {
    const gate = new SpeechGate(25);
    for (let i = 0; i < 60; i++) gate.push(roomFloor);
    let early = 0;
    for (let i = 0; i < 8; i++) if (gate.push(speechLoud)) early++;
    // 20 frames * 20 ms = 400 ms pause mid-command
    for (let i = 0; i < 20; i++) if (gate.push(silence)) early++;
    for (let i = 0; i < 8; i++) if (gate.push(speechSoft)) early++;
    let finalClip: Float32Array | undefined;
    for (let i = 0; i < 26; i++) {
      const c = gate.push(silence);
      if (c) finalClip = c;
    }
    return early === 0 && !!finalClip && finalClip.length >= 60 * FRAME;
  }),
  runScenario("steady-fan-noise-no-repeat", () => {
    const gate = new SpeechGate(25);
    for (let i = 0; i < 12; i++) gate.push(speechLoud);
    let clips = 0;
    for (let i = 0; i < 120; i++) {
      if (gate.push(fanNoise)) clips++;
    }
    return clips === 1 && gate.voiced === 0;
  }),
  runScenario("rapid-navigation-endpoint", () => {
    const gate = new SpeechGate(6);
    for (let i = 0; i < 8; i++) gate.push(speechLoud);
    let clipped: Float32Array | undefined;
    for (let i = 0; i < 6; i++) {
      const c = gate.push(silence);
      if (c) clipped = c;
    }
    return (
      !!clipped &&
      gate.endpointFrames === 6 &&
      classify("next tab") === "key" &&
      classify("cancel that") === "interrupt" &&
      classify("stop") === "stop"
    );
  }),
];

let totalPassed = 0;
let totalFailed = 0;
for (const r of results) {
  totalPassed += r.passed;
  totalFailed += r.failed;
  console.log(
    `${r.name}: ${r.passed}/${r.passed + r.failed} passed · p50 ${r.p50Ms} ms · p95 ${r.p95Ms} ms`,
  );
}
const total = totalPassed + totalFailed;
const rate = ((totalPassed / total) * 100).toFixed(1);
console.log(`voice-bench total: ${totalPassed}/${total} (${rate}%), failed=${totalFailed}`);
if (totalFailed > 0) {
  process.exitCode = 1;
}
