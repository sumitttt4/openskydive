import {Buddy,type Look} from "./Buddy"
import { useEffect, useState } from "react";
import { listenEvent } from "../tauriApi";
import type { StageOverlayEvent } from "../types";

const INITIAL_STAGE: StageOverlayEvent = {
  visible: false,
  mode: "dry_run",
  phase: "idle",
  pointerNorm: null,
  highlightLabel: null,
  statusText: "",
  recentTrail: [],
};

export function StageOverlay() {
  const [look,setLook]=useState<Look|null>(null)
  useEffect(()=>{
    const listeners=[listenEvent<Look>("live://look",setLook),listenEvent("live://closed",()=>setLook(null))]
    return ()=>listeners.forEach(p=>void p.then(off=>off()))
  },[])
  const [stage, setStage] = useState<StageOverlayEvent>(INITIAL_STAGE);

  useEffect(() => {
    document.documentElement.classList.add("capsule-mode");
    let unlisten: (() => void) | undefined;
    listenEvent<StageOverlayEvent>("agent://stage", (payload) => {
      setStage(payload);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      document.documentElement.classList.remove("capsule-mode");
      unlisten?.();
    };
  }, []);

  if (!stage.visible) {
    return null;
  }

  const modeColor =
    stage.mode === "guide" ? "#2DD4BF" : stage.mode === "dry_run"
      ? "#F59E0B"
      : stage.mode === "target_app"
        ? "#A78BFA"
        : "#38BDF8";

  const modeLabel =
    stage.mode === "guide" ? "GUIDE · YOUR TURN" : stage.mode === "dry_run"
      ? "DRY-RUN PREVIEW"
      : stage.mode === "target_app"
        ? "TARGET APP"
        : "DRIVING WINDOWS";

  const ptr = stage.pointerNorm;

  return (
    <div className="fixed inset-0 pointer-events-none select-none overflow-hidden">
      {/* Subtle perimeter border signaling active screen control */}
      <div
        className="fixed inset-0 transition-opacity duration-200"
        style={{
          boxShadow: `inset 0 0 0 2px ${modeColor}66`,
        }}
      />

      {/* Top-right status HUD */}
      <div className="fixed top-4 right-4 flex items-center gap-2.5 rounded-full bg-[#090B10]/90 px-3.5 py-2 text-white shadow-2xl border border-white/12 backdrop-blur-md">
        <span
          className="h-2 w-2 rounded-full animate-pulse"
          style={{ backgroundColor: modeColor }}
        />
        <span className="font-mono text-[10px] font-semibold tracking-wider uppercase" style={{ color: modeColor }}>
          {modeLabel}
        </span>
        {stage.statusText && (
          <span className={stage.mode === "guide" ? "max-w-[48vw] break-words text-sm text-white" : "max-w-[260px] truncate text-[12px] text-white/85"}>
            {stage.statusText}
          </span>
        )}
        <span className="rounded bg-white/10 px-1.5 py-0.5 font-mono text-[10px] text-white/70">
          Esc x2 stop
        </span>
      </div>

      {/* Breadcrumb trail SVG */}
      {stage.recentTrail.length > 1 && (
        <svg className="fixed inset-0 h-full w-full" viewBox="0 0 1000 1000" preserveAspectRatio="none">
          <polyline
            fill="none"
            stroke={modeColor}
            strokeOpacity="0.45"
            strokeWidth="2.5"
            strokeDasharray="6 6"
            points={stage.recentTrail.map(([x, y]) => `${x},${y}`).join(" ")}
          />
          {stage.recentTrail.map(([x, y], idx) => (
            <circle
              key={`${idx}-${x}-${y}`}
              cx={x}
              cy={y}
              r={idx === stage.recentTrail.length - 1 ? 5 : 3}
              fill={modeColor}
              fillOpacity={0.3 + (idx / stage.recentTrail.length) * 0.6}
            />
          ))}
        </svg>
      )}

      {/* Animated companion pointer + target reticle */}
      {ptr && (
        <div
          className="fixed transition-all duration-200 ease-out"
          style={{
            left: `${ptr[0] / 10}%`,
            top: `${ptr[1] / 10}%`,
            transform: "translate(-50%, -50%)",
          }}
        >
          {look&&<div className="absolute" style={{left:ptr[0]>800?-35:45,top:ptr[1]>800?-40:40}}><Buddy look={look} mood="working"/></div>}
          {/* Pulsing outer ring */}
          <div
            className="h-12 w-12 rounded-full animate-ping opacity-35"
            style={{ backgroundColor: modeColor }}
          />
          {/* Crisp target reticle */}
          <div
            className="absolute inset-0 m-auto h-7 w-7 rounded-full border-2 flex items-center justify-center shadow-lg"
            style={{
              borderColor: modeColor,
              backgroundColor: `${modeColor}22`,
            }}
          >
            <div
              className="h-2 w-2 rounded-full"
              style={{ backgroundColor: modeColor }}
            />
          </div>

          {/* Floating companion action pill */}
          {stage.highlightLabel && (
            <div className="absolute left-7 top-1 whitespace-nowrap rounded-lg bg-[#090B10]/95 px-2.5 py-1 text-[11px] font-medium text-white shadow-xl border border-white/15">
              <span className="font-mono text-[10px] mr-1.5" style={{ color: modeColor }}>
                SKYDIVE
              </span>
              {stage.highlightLabel}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
