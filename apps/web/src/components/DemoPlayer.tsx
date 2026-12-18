"use client";

import { useEffect, useRef, useState } from "react";
import { Pause, Play } from "lucide-react";
import { FluidOrb } from "./FluidOrb";

/**
 * A short, looping walkthrough of a real OpenSkydive run: the floating pill listens,
 * the pointer works in the app, typed text appears, and the pill asks before the
 * one irreversible click you did not already ask for. It is a simulation drawn in HTML, labelled as such.
 */

type Kind = "compose" | "mail" | "search" | "notes";

interface Scenario {
  name: string;
  said: string;
  pill: string;
  app: string;
  where: string;
  kind: Kind;
  typed: string;
  /** The final click. Risky ones ask for approval first. */
  action: string;
  /** What the button reads once the action has happened. */
  doneLabel: string;
  risky: boolean;
  /** Step 3 when nothing asks: why not. */
  noAsk?: string;
  done: string;
}

const SCENARIOS: Scenario[] = [
  { name: "Post", said: "Post this on X: OpenSkydive 0.4 is out. Faster typing and fewer approvals.",
    pill: "Post on X", app: "Browser", where: "x.com/compose/post", kind: "compose",
    typed: "OpenSkydive 0.4 is out. Faster typing and fewer approvals.", action: "Post", doneLabel: "Posted", risky: false,
    noAsk: "You said post, no extra ask", done: "Posted. You already said post" },
  { name: "Email", said: "Write to Maya that the Windows build is ready to test.",
    pill: "Email Maya", app: "Mail", where: "To: Maya", kind: "mail",
    typed: "Hi Maya, the Windows build is ready to test. Can you try it today?", action: "Send", doneLabel: "Sent", risky: true,
    done: "Sent after you approved. You never said send" },
  { name: "Search", said: "Search for laptops under 60,000 rupees.",
    pill: "Search laptops", app: "Browser", where: "New tab", kind: "search",
    typed: "best laptops under 60000", action: "Enter", doneLabel: "", risky: false,
    done: "Results open. No approval needed" },
  { name: "Notes", said: "Draft a launch checklist in Notepad.",
    pill: "Launch checklist", app: "Notepad", where: "launch.txt", kind: "notes",
    typed: "1. Test the installer\n2. Record a voice demo\n3. Publish the notes", action: "Save", doneLabel: "Saved", risky: false,
    done: "Drafted in Notepad" },
];

const SAY_MS = 2300, THINK_MS = 800, MOVE_MS = 900, CHAR_MS = 30, ASK_MS = 1500, HOLD_MS = 2600;

type Phase = "listening" | "thinking" | "moving" | "typing" | "aiming" | "asking" | "acting" | "done";

function timeline(s: Scenario) {
  const typeAt = SAY_MS + THINK_MS + MOVE_MS;
  const typeEnd = typeAt + s.typed.length * CHAR_MS;
  const aimEnd = typeEnd + MOVE_MS;
  const askEnd = aimEnd + (s.risky ? ASK_MS : 0);
  const actEnd = askEnd + 500;
  return { typeAt, typeEnd, aimEnd, askEnd, actEnd, total: actEnd + HOLD_MS };
}

function phaseAt(s: Scenario, t: number): Phase {
  const m = timeline(s);
  if (t < SAY_MS) return "listening";
  if (t < SAY_MS + THINK_MS) return "thinking";
  if (t < m.typeAt) return "moving";
  if (t < m.typeEnd) return "typing";
  if (t < m.aimEnd) return "aiming";
  if (t < m.askEnd) return "asking";
  if (t < m.actEnd) return "acting";
  return "done";
}

const PILL_LABEL: Record<Phase, string> = {
  listening: "Listening", thinking: "Thinking", moving: "Working", typing: "Typing",
  aiming: "Working", asking: "Approve this step?", acting: "Working", done: "Done",
};

/** The pill's fluid orb: blue while it listens and works, amber when it asks, green when done. */
const ORB_LOOK: Record<Phase, { color: string; speed: number }> = {
  listening: { color: "#1a73f2", speed: 2.2 }, thinking: { color: "#6b5cff", speed: 3.2 },
  moving: { color: "#1a73f2", speed: 2.4 }, typing: { color: "#1a73f2", speed: 2.4 },
  aiming: { color: "#1a73f2", speed: 2.4 }, asking: { color: "#e39a10", speed: 1.2 },
  acting: { color: "#1a73f2", speed: 2.4 }, done: { color: "#13a36a", speed: 0.8 },
};

const CAPTIONS = ["Say it, or type it", "It works in your app", "You approve the risky click"];

function captionIndex(p: Phase, risky: boolean) {
  if (p === "listening" || p === "thinking") return 0;
  if (p === "asking" || (risky && (p === "acting" || p === "done"))) return 2;
  return 1;
}

export function DemoPlayer() {
  const [index, setIndex] = useState(0);
  const [t, setT] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [reduced, setReduced] = useState(false);
  const last = useRef<number | null>(null);
  const scenario = SCENARIOS[index];
  const m = timeline(scenario);

  useEffect(() => {
    const query = window.matchMedia("(prefers-reduced-motion: reduce)");
    const apply = () => { setReduced(query.matches); if (query.matches) setPlaying(false); };
    apply();
    query.addEventListener("change", apply);
    return () => query.removeEventListener("change", apply);
  }, []);

  useEffect(() => {
    if (!playing) { last.current = null; return; }
    let frame = 0;
    const tick = (now: number) => {
      const step = last.current == null ? 0 : Math.min(64, now - last.current);
      last.current = now;
      setT(prev => {
        const next = prev + step;
        if (next >= timeline(SCENARIOS[index]).total) {
          setIndex(i => (i + 1) % SCENARIOS.length);
          return 0;
        }
        return next;
      });
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [playing, index]);

  const time = reduced && !playing ? m.total - 1 : t;
  const phase = phaseAt(scenario, time);
  const saidWords = scenario.said.split(" ");
  const heard = phase === "listening" ? saidWords.slice(0, Math.ceil((time / SAY_MS) * saidWords.length)).join(" ") : scenario.said;
  const typedCount = phase === "typing" ? Math.floor((time - m.typeAt) / CHAR_MS) : ["aiming", "asking", "acting", "done"].includes(phase) ? scenario.typed.length : 0;
  const typed = scenario.typed.slice(0, typedCount);
  const pointer = phase === "listening" || phase === "thinking" ? "rest"
    : phase === "moving" || phase === "typing" ? "field" : "action";
  const clicking = (phase === "typing" && time - m.typeAt < 220) || (phase === "acting" && time - m.askEnd < 260);
  const progress = Math.min(1, time / m.total);
  const cap = captionIndex(phase, scenario.risky || !!scenario.noAsk);

  return (
    <figure className="demo" aria-label="Simulation of OpenSkydive running a task">
      <div className="demoTabs" role="group" aria-label="Example tasks">
        {SCENARIOS.map((s, i) => (
          <button key={s.name} type="button" aria-pressed={i === index}
            onClick={() => { setIndex(i); setT(0); }}>{s.name}</button>
        ))}
      </div>

      <div className="demoScreen" data-phase={phase} data-kind={scenario.kind}>
        <div className="demoPill" data-phase={phase} aria-live="polite">
          <span className="demoOrb"><FluidOrb {...ORB_LOOK[phase]} /></span>
          <span className="demoPillText">
            <small>{PILL_LABEL[phase]}</small>
            <strong>{phase === "listening" ? heard || "…" : phase === "asking" ? `Click "${scenario.action}"` : scenario.pill}</strong>
          </span>
          {phase === "asking"
            ? <><span className="demoSkip">Skip</span><span className="demoApprove" data-pressed={time > m.askEnd - 420}>Approve</span></>
            : phase !== "done" && <span className="demoStop" aria-hidden />}
        </div>

        <div className="demoWindow">
          <div className="demoBar"><span>{scenario.app}</span><em>{scenario.where}</em><span className="demoDots" aria-hidden><b /><b /><b /></span></div>
          <div className="demoBody">
            {scenario.kind === "search" && <div className="demoSearchLogo">Search</div>}
            {scenario.kind === "mail" && <div className="demoMeta"><b>To</b> Maya <b>Subject</b> Windows build</div>}
            <div className="demoField" data-focus={phase !== "listening" && phase !== "thinking" && phase !== "moving"}>
              {typed}{phase === "typing" && <span className="demoCaret" />}
              {!typed && <span className="demoPlaceholder">{scenario.kind === "compose" ? "What is happening?" : scenario.kind === "search" ? "Search or type a URL" : scenario.kind === "mail" ? "Write a message" : ""}</span>}
            </div>
            {scenario.kind === "search" && phase === "done" && (
              <ul className="demoResults"><li /><li /><li /></ul>
            )}
            <div className="demoActions">
              {scenario.kind === "search"
                ? <kbd className="demoKey" data-hot={phase === "acting"}>Enter</kbd>
                : <span className="demoButton" data-hot={pointer === "action"} data-done={phase === "done"}>
                    {phase === "done" ? "✓ " + scenario.doneLabel : scenario.action}
                  </span>}
            </div>
          </div>
          {phase === "done" && <div className="demoToast">{scenario.done}</div>}
        </div>

        <svg className="demoPointer" data-at={pointer} data-kind={scenario.kind} data-click={clicking} viewBox="0 0 24 24" aria-hidden>
          <path d="M4 2 20 11.5 12.6 13.4 8.7 20.6Z" />
        </svg>
      </div>

      <figcaption className="demoFoot">
        <button type="button" className="demoPlay" onClick={() => setPlaying(p => !p)}
          aria-label={playing ? "Pause demo" : "Play demo"}>{playing ? <Pause size={14} /> : <Play size={14} />}</button>
        <ol className="demoSteps">
          {CAPTIONS.map((c, i) => (
            <li key={c} data-n={i + 1} data-on={i === cap} data-skip={i === 2 && !scenario.risky}>{i === 2 && !scenario.risky ? scenario.noAsk ?? "Nothing risky, no approval" : c}</li>
          ))}
        </ol>
        <span className="demoProgress" style={{ transform: `scaleX(${progress})` }} />
      </figcaption>
      <small className="demoNote">Simulation of a real run</small>
    </figure>
  );
}
