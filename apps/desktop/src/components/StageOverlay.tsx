import { useEffect, useState } from "react";
import { listenEvent } from "../tauriApi";
import type { AgentStatusEvent, StageOverlayEvent } from "../types";
import { Buddy, type Look } from "./Buddy";
import { Canopy } from "./Parachute";
import { useTaskProgress } from "./TaskProgress";
import "./stage.css";

const INITIAL_STAGE: StageOverlayEvent = {
  visible: false,
  mode: "dry_run",
  phase: "idle",
  pointerNorm: null,
  highlightLabel: null,
  statusText: "",
  recentTrail: [],
};

/** Click-through layer over the whole screen: a thin frame, and the OpenSkydive cursor. */
export function StageOverlay() {
  const [look, setLook] = useState<Look | null>(null);
  const [stage, setStage] = useState<StageOverlayEvent>(INITIAL_STAGE);
  const [agent, setAgent] = useState<AgentStatusEvent | null>(null);
  const [clicks, setClicks] = useState(0);
  const progress = useTaskProgress(agent);

  useEffect(() => {
    document.documentElement.classList.add("capsule-mode");
    const listeners = [
      listenEvent<Look>("live://look", setLook),
      listenEvent("live://closed", () => setLook(null)),
      listenEvent<AgentStatusEvent>("agent://status", setAgent),
      listenEvent<StageOverlayEvent>("agent://stage", next => {
        setStage(next);
        if (next.phase === "clicked") setClicks(n => n + 1);
      }),
    ];
    return () => {
      document.documentElement.classList.remove("capsule-mode");
      listeners.forEach(p => void p.then(off => off()).catch(() => {}));
    };
  }, []);

  if (!stage.visible) return null;

  const preview = stage.mode === "dry_run" || stage.mode === "guide";
  const point = stage.pointerNorm;
  // Near the right or bottom edge the label goes to the other side.
  const left = !!point && point[0] > 780, up = !!point && point[1] > 880;
  return (
    <div className="stage" data-preview={preview || undefined}>
      <div className="stageFrame" />
      {stage.mode === "guide" && stage.statusText && <div className="stageHint">{stage.statusText}</div>}
      {point && (
        <div className="diver" data-phase={stage.phase} data-left={left || undefined} data-up={up || undefined}
          style={{ transform: `translate(${point[0] / 10}vw, ${point[1] / 10}vh)` }}>
          {stage.phase === "clicked" && <span key={clicks} className="diverRipple" />}
          {point[1] > 90 && <Canopy />}
          <svg className="diverArrow" aria-hidden viewBox="0 0 26 32" width="30" height="37">
            <path d="M2 2 2 24.5 7.9 19.1 11.8 27.8 16.4 25.8 12.6 17.3 20.4 17Z"
              fill="#ff6a2b" stroke="#fff" strokeWidth="2.2" strokeLinejoin="round" />
          </svg>
          {stage.highlightLabel && (
            <div className="diverLabel">
              <span>{stage.highlightLabel}</span>
              {progress && !preview && <b>{progress.done}/{progress.total}</b>}
            </div>
          )}
          {look && <div className="diverBuddy"><Buddy look={look} mood="working" /></div>}
        </div>
      )}
    </div>
  );
}
