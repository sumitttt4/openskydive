import type { CSSProperties } from "react";
import antigravity from "../assets/logos/antigravity-color.svg";
import claude from "../assets/logos/claude-color.svg";
import cursor from "../assets/logos/cursor.svg";
import gemini from "../assets/logos/gemini-color.svg";
import lmstudio from "../assets/logos/lmstudio.svg";
import ollama from "../assets/logos/ollama.svg";
import openai from "../assets/logos/openai.svg";
import opencode from "../assets/logos/opencode.svg";
import openrouter from "../assets/logos/openrouter.svg";
import { Cpu } from "./icons";

const COLOR: Record<string, string> = { claude, gemini, antigravity };
/** One-color marks take the text color, so they work in light and dark. */
const PLAIN: Record<string, string> = { openai, openrouter, ollama, lmstudio, opencode, cursor };
const BRAND: Record<string, string> = {
  chatgpt: "openai", openai: "openai", codex: "openai",
  anthropic: "claude", "claude-cli": "claude",
  gemini: "gemini", openrouter: "openrouter", ollama: "ollama", lmstudio: "lmstudio", opencode: "opencode",
};

/** The mark of the AI in `spec`, such as "chatgpt:gpt-5" or "acp:cursor". */
export function AiLogo({ spec, size = 18 }: { spec: string; size?: number }) {
  const [vendor, model = ""] = spec.toLowerCase().split(":");
  const name = vendor === "acp" ? model.split("/")[0] : BRAND[vendor] ?? "";
  if (COLOR[name]) return <img className="aiLogo" data-logo={name} src={COLOR[name]} width={size} height={size} alt="" />;
  if (PLAIN[name]) {
    const mask = `url("${PLAIN[name]}") center/contain no-repeat`;
    const style: CSSProperties = { display: "inline-block", flex: "none", width: size, height: size, background: "currentColor", mask, WebkitMask: mask };
    return <span className="aiLogo" data-logo={name} aria-hidden="true" style={style} />;
  }
  return <Cpu size={size} />;
}
