import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { AgentPill, OverlayPill, taskLabel } from "../components/Capsule";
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

  it("counts the finished parts and names the one it works on", () => {
    const pill = (phase: AgentStatusEvent["phase"], done: number) => <AgentPill agent={event(phase, "add 8 items to my cart")}
      progress={{ runId: "r", done, total: 8, part: "add eggs" }} dark stopError={false} onStop={() => {}} onResume={() => {}} />;
    const { rerender } = render(pill("acting", 2));
    expect(screen.getByRole("status").textContent).toContain("2/8 done");
    expect(screen.getByRole("status").textContent).toContain("Add eggs");
    expect(screen.getByRole("progressbar").getAttribute("aria-valuetext")).toBe("2 of 8 done. Now: add eggs");
    rerender(pill("completed", 8));
    expect(screen.getByRole("status").textContent).toContain("Add 8 items to my cart");
    expect(screen.queryByRole("progressbar")).toBeNull();
  });

  it("asks what to change while a task is on hold, and never says it is transcribing", () => {
    const look = { style: "capsule", theme: "dark", accent: "#10B981", pet: "" } as const;
    const pill = { look, bars: [0], seconds: "1.0", shortcut: "Alt+Space" };
    const { container, rerender } = render(<OverlayPill {...pill} phase="listening" message="Change" />);
    expect(container.textContent).toContain("Say what to change");
    rerender(<OverlayPill {...pill} phase="transcribing" partial="make it red" />);
    expect(container.textContent).toContain("make it red");
    expect(container.textContent).not.toMatch(/transcrib/i);
    const onStop = vi.fn();
    rerender(<OverlayPill {...pill} phase="transcribing" onStop={onStop} />);
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(onStop).toHaveBeenCalledOnce();
  });

  it("approves or skips a step from the pill, but not with Windows Hello on", () => {
    const onAnswer = vi.fn();
    const asking = { ...event("awaiting_confirm"), confirm: { runId: "r", stepIndex: 4, commandLabel: 'Click "Post"', raw: "", reason: "Looks irreversible", riskScore: 0.9 } } as AgentStatusEvent;
    const { rerender } = render(<AgentPill agent={asking} dark stopError={false} onStop={() => {}} onResume={() => {}} onAnswer={onAnswer} />);
    expect(screen.getByRole("status").textContent).toContain('Click "Post"');
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    fireEvent.click(screen.getByRole("button", { name: "Skip this step" }));
    expect(onAnswer.mock.calls).toEqual([[true], [false]]);
    localStorage.setItem("hello-confirm", "1");
    rerender(<AgentPill agent={{ ...asking }} dark stopError={false} onStop={() => {}} onResume={() => {}} onAnswer={onAnswer} />);
    expect(screen.queryByRole("button", { name: "Approve" })).toBeNull();
    expect(screen.getByRole("status").textContent).toContain("Approve in OpenSkydive");
    localStorage.removeItem("hello-confirm");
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
