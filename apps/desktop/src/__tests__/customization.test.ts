import { describe, expect, it } from "vitest";
import { contrastText, formatShortcut, shortcutFromEvent } from "../customization";

const key = (code: string, mods: Partial<KeyboardEvent> = {}) =>
  ({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods }) as KeyboardEvent;

describe("formatShortcut", () => {
  it("renders friendly names", () => {
    expect(formatShortcut("Control+Shift+KeyD")).toBe("Ctrl + Shift + D");
    expect(formatShortcut("Super+Digit5")).toBe("Win + 5");
    expect(formatShortcut("Alt+Space")).toBe("Alt + Space");
  });
});

describe("shortcutFromEvent", () => {
  it("builds combos with a strong modifier", () => {
    expect(shortcutFromEvent(key("KeyV", { altKey: true, shiftKey: true }))).toBe("Alt+Shift+KeyV");
  });
  it("allows bare function keys", () => {
    expect(shortcutFromEvent(key("F9"))).toBe("F9");
  });
  it("rejects plain letters and modifier-only presses", () => {
    expect(shortcutFromEvent(key("KeyA"))).toBeNull();
    expect(shortcutFromEvent(key("KeyA", { shiftKey: true }))).toBeNull();
    expect(shortcutFromEvent(key("ControlLeft", { ctrlKey: true }))).toBeNull();
  });
});

describe("contrastText", () => {
  it("picks readable text", () => {
    expect(contrastText("#FFFFFF")).toBe("#111111");
    expect(contrastText("#111111")).toBe("#FFFFFF");
  });
});
