import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { AgentPill, taskLabel } from "../components/Capsule";
import type { AgentStatusEvent } from "../types";

const event = (phase: AgentStatusEvent["phase"], task = "play 2048."): AgentStatusEvent => ({
  runId: "r", phase, task, mode: "drive", modelSpec: "demo:scripted", turn: 1, maxTurns: 10,
  message: "", appExe: "", isElevated: false, elapsedMs: 0, confirm: null,
} as unknown as AgentStatusEvent);

afterEach(cleanup);

describe("task pill", () => {
  it("shows the task as a short label", () => {
    expect(taskLabel("  play   2048. ")).toBe("Play 2048");
    render(<AgentPill agent={event("acting")} dark stopError={false} onStop={() => {}} onResume={() => {}} />);
    expect(screen.getByRole("status").textContent).toContain("Play 2048");
    expect(screen.getByRole("status").textContent).toContain("Working");
  });

  it("offers Resume only while paused and stops from the pill", () => {
    const onStop = vi.fn(), onResume = vi.fn();
    const { rerender } = render(<AgentPill agent={event("acting")} dark stopError={false} onStop={onStop} onResume={onResume} />);
    expect(screen.queryByRole("button", { name: "Resume" })).toBeNull();
    rerender(<AgentPill agent={event("paused")} dark stopError={false} onStop={onStop} onResume={onResume} />);
    fireEvent.click(screen.getByRole("button", { name: "Resume" }));
    fireEvent.click(screen.getByRole("button", { name: "Stop task" }));
    expect(onResume).toHaveBeenCalledOnce();
    expect(onStop).toHaveBeenCalledOnce();
  });

  it("hides controls once the run is finished", () => {
    render(<AgentPill agent={event("completed")} dark={false} stopError={false} onStop={() => {}} onResume={() => {}} />);
    expect(screen.queryAllByRole("button")).toHaveLength(0);
  });
});

describe("listening pill", () => {
  it("shows the newest words of a long transcript", async () => {
    const { latestWords } = await import("../components/Capsule");
    expect(latestWords("open notepad")).toBe("open notepad");
    expect(latestWords("open notepad and write a shopping list with eggs and milk")).toBe("…a shopping list with eggs and milk");
  });
});
