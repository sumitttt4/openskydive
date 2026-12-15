// Shared customization data and helpers used by onboarding, settings and the overlay.

export const PET_PRESETS: { emoji: string; name: string }[] = [
  { emoji: "🐶", name: "Dog" },
  { emoji: "🐱", name: "Cat" },
  { emoji: "🦊", name: "Fox" },
  { emoji: "🐼", name: "Panda" },
  { emoji: "🐰", name: "Bunny" },
  { emoji: "🐹", name: "Hamster" },
  { emoji: "🐸", name: "Frog" },
  { emoji: "🐧", name: "Penguin" },
  { emoji: "🦉", name: "Owl" },
  { emoji: "🐢", name: "Turtle" },
  { emoji: "🐙", name: "Octopus" },
  { emoji: "🦄", name: "Unicorn" },
  { emoji: "🐨", name: "Koala" },
  { emoji: "🦁", name: "Lion" },
  { emoji: "🐝", name: "Bee" },
  { emoji: "🦖", name: "Dino" },
];

export const ACCENT_PRESETS = [
  "#10B981", // emerald
  "#3B82F6", // blue
  "#8B5CF6", // violet
  "#EC4899", // pink
  "#F43F5E", // rose
  "#F97316", // orange
  "#EAB308", // yellow
  "#14B8A6", // teal
  "#FFFFFF", // white
];

/** "Control+Shift+KeyD" -> "Ctrl + Shift + D" */
export function formatShortcut(shortcut: string): string {
  return shortcut
    .split("+")
    .map((part) => {
      if (part === "Control") return "Ctrl";
      if (part === "Super") return "Win";
      if (/^Key[A-Z]$/.test(part)) return part.slice(3);
      if (/^Digit\d$/.test(part)) return part.slice(5);
      if (part.startsWith("Numpad")) return `Num ${part.slice(6)}`;
      return part;
    })
    .join(" + ");
}

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "AltLeft",
  "AltRight",
  "ShiftLeft",
  "ShiftRight",
  "MetaLeft",
  "MetaRight",
]);

/**
 * Converts a keydown into a global-shortcut string ("Alt+Space", "Control+Shift+KeyD", "F9").
 * Returns null while only modifiers are held, or for combos that would break normal typing
 * (a plain letter/digit without Ctrl/Alt/Win).
 */
export function shortcutFromEvent(e: KeyboardEvent): string | null {
  if (MODIFIER_CODES.has(e.code)) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Control");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  const isFunctionKey = /^F([1-9]|1\d|2[0-4])$/.test(e.code);
  const hasStrongMod = e.ctrlKey || e.altKey || e.metaKey;
  if (!isFunctionKey && !hasStrongMod) return null;
  return [...mods, e.code].join("+");
}

/** Readable text color (#111 or #fff) for a given hex background. */
export function contrastText(hex: string): string {
  const n = parseInt(hex.replace("#", ""), 16);
  const r = (n >> 16) & 255;
  const g = (n >> 8) & 255;
  const b = n & 255;
  return 0.299 * r + 0.587 * g + 0.114 * b > 160 ? "#111111" : "#FFFFFF";
}
