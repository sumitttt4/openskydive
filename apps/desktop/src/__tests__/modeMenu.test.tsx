import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

afterEach(cleanup);
import { ModeMenu } from "../components/ModeMenu";
import { defaultModeFor } from "../components/SkydiveDashboard";

it("opens a menu of the four modes and picks one", () => {
  const onChange = vi.fn();
  render(<ModeMenu value="drive" onChange={onChange} />);
  const trigger = screen.getByRole("button", { name: "Control mode" });
  expect(trigger.textContent).toBe("Do it for me");
  fireEvent.click(trigger);
  const items = screen.getAllByRole("menuitemradio");
  expect(items.map(i => i.querySelector("strong")?.textContent)).toEqual([
    "Do it for me", "Control one window", "Guide me step by step", "Show me first",
  ]);
  expect(items[0].getAttribute("aria-checked")).toBe("true");
  fireEvent.click(items[1]);
  expect(onChange).toHaveBeenCalledWith("target_app");
  expect(screen.queryByRole("menu")).toBeNull();
});

it("closes on Escape without changing the mode", () => {
  const onChange = vi.fn();
  render(<ModeMenu value="dry_run" onChange={onChange} />);
  fireEvent.click(screen.getByRole("button", { name: "Control mode" }));
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(onChange).not.toHaveBeenCalled();
});

it("keeps acting modes off in the offline demo", () => {
  render(<ModeMenu value="dry_run" demo onChange={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Control mode" }));
  const [drive, oneWindow, guide] = screen.getAllByRole("menuitemradio") as HTMLButtonElement[];
  expect(drive.disabled).toBe(true);
  expect(guide.disabled).toBe(true);
  expect(oneWindow.disabled).toBe(false);
  expect(oneWindow.textContent).toContain("Practice arrow keys");
});

it("starts a connected AI in Do it for me", () => {
  expect(defaultModeFor("openai:gpt-4o")).toBe("drive");
  expect(defaultModeFor("demo:scripted")).toBe("dry_run");
});

it("names the speech engine in the timing note", async () => {
  const { engineName } = await import("../components/SkydiveDashboard");
  expect(engineName("parakeet-tdt-v3")).toBe("Parakeet");
  expect(engineName("whisper-large-v3-turbo")).toBe("Whisper Large v3 Turbo");
  expect(engineName("whisper-small-en")).toBe("Whisper Small");
});
