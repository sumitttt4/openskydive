import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import type { AgentMode } from "../types";
import { AppWindow, Check, ChevronDown, Compass, Eye, MousePointer2, type Icon } from "./icons";

type Option = { mode: AgentMode; label: string; desc: string; icon: Icon };

/** Order: the mode that actually does the work comes first. */
export const MODE_OPTIONS: Option[] = [
  { mode: "drive", label: "Do it for me", desc: "Clicks and types across apps. Asks before anything risky.", icon: MousePointer2 },
  { mode: "target_app", label: "Control one window", desc: "Acts only in the window you pick.", icon: AppWindow },
  { mode: "guide", label: "Guide me step by step", desc: "Points at the next step. You click.", icon: Compass },
  { mode: "dry_run", label: "Show me first", desc: "Shows what it would do. Nothing changes.", icon: Eye },
];

export function modeLabel(mode: AgentMode, demo = false) {
  if (demo && mode === "target_app") return "Practice arrow keys";
  return MODE_OPTIONS.find(o => o.mode === mode)?.label ?? "Show me first";
}

type Props = {
  value: AgentMode;
  onChange: (mode: AgentMode) => void;
  disabled?: boolean;
  /** The offline demo can only preview or practise in one window. */
  demo?: boolean;
};

/** Mode picker for Mission Control: a button that opens a short menu. */
export function ModeMenu({ value, onChange, disabled, demo }: Props) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const items = useRef<(HTMLButtonElement | null)[]>([]);
  const menuId = useId();
  const current = MODE_OPTIONS.find(o => o.mode === value) ?? MODE_OPTIONS[3];
  const CurrentIcon = current.icon;
  const blocked = (mode: AgentMode) => !!demo && (mode === "drive" || mode === "guide");

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => { if (!root.current?.contains(e.target as Node)) setOpen(false) };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);

  useEffect(() => { if (open) items.current[active]?.focus() }, [open, active]);
  useEffect(() => { if (disabled) setOpen(false) }, [disabled]);

  const openMenu = () => {
    setActive(Math.max(0, MODE_OPTIONS.findIndex(o => o.mode === value)));
    setOpen(true);
  };
  const move = (step: number) => {
    let next = active;
    for (let i = 0; i < MODE_OPTIONS.length; i++) {
      next = (next + step + MODE_OPTIONS.length) % MODE_OPTIONS.length;
      if (!blocked(MODE_OPTIONS[next].mode)) break;
    }
    setActive(next);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") { e.preventDefault(); setOpen(false); root.current?.querySelector<HTMLButtonElement>(".modeTrigger")?.focus() }
    else if (e.key === "ArrowDown") { e.preventDefault(); move(1) }
    else if (e.key === "ArrowUp") { e.preventDefault(); move(-1) }
    else if (e.key === "Tab") setOpen(false);
  };
  const choose = (mode: AgentMode) => {
    setOpen(false);
    if (mode !== value) onChange(mode);
    root.current?.querySelector<HTMLButtonElement>(".modeTrigger")?.focus();
  };

  return (
    <div className="modeMenu" ref={root} onKeyDown={open ? onKey : undefined}>
      <button type="button" className="modeTrigger" aria-label="Control mode" aria-haspopup="menu"
        aria-expanded={open} aria-controls={open ? menuId : undefined} disabled={disabled}
        data-mode={value} title={current.desc}
        onClick={() => (open ? setOpen(false) : openMenu())}
        onKeyDown={e => { if (!open && (e.key === "ArrowDown" || e.key === "ArrowUp")) { e.preventDefault(); openMenu() } }}>
        <CurrentIcon size={15} />
        <span>{modeLabel(value, demo)}</span>
        <ChevronDown size={13} className="modeChevron" />
      </button>
      {open && (
        <div className="modeList" role="menu" id={menuId} aria-label="Control mode">
          {MODE_OPTIONS.map((o, i) => {
            const ItemIcon = o.icon;
            const off = blocked(o.mode);
            return (
              <button key={o.mode} type="button" role="menuitemradio" aria-checked={o.mode === value}
                ref={el => { items.current[i] = el }} tabIndex={i === active ? 0 : -1}
                className="modeItem" data-mode={o.mode} disabled={off}
                onMouseEnter={() => !off && setActive(i)} onClick={() => choose(o.mode)}>
                <ItemIcon size={16} className="modeItemIcon" />
                <span className="modeItemText">
                  <strong>{modeLabel(o.mode, demo)}</strong>
                  <small>{off ? "Connect an AI to use this." : o.desc}</small>
                </span>
                {o.mode === value && <Check size={15} className="modeItemCheck" />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
