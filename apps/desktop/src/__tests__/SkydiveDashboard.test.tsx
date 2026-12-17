import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen, fireEvent, waitFor } from "@testing-library/react";
import { App } from "../App";

afterEach(() => { cleanup(); localStorage.clear(); });

describe("OpenSkydive Windows Desktop UI", () => {
  it("renders Mission Control in Dry-Run mode by default and switches tabs", async () => {
    render(<App />);
    fireEvent.click(await screen.findByText("Skip to Mission Control"));

    await waitFor(() => {
      expect(screen.getByRole("heading", {name:"Mission Control"})).toBeTruthy();
    });

    expect(screen.getByText("OpenSkydive")).toBeTruthy();
    expect((screen.getByLabelText("Control mode") as HTMLSelectElement).value).toBe("dry_run");

    // Switch to Providers tab
    fireEvent.click(screen.getByText("Providers"));
    expect(screen.getByRole("heading",{ name:"Providers" })).toBeTruthy();
    expect(screen.getByText("OpenRouter")).toBeTruthy();
    for (const label of ["Ollama", "LM Studio", "Custom endpoint"]) {
      expect(screen.getByText(label)).toBeTruthy();
    }
    fireEvent.click(screen.getByText("LM Studio"));
    await screen.findByDisplayValue("http://localhost:1234/v1");
    expect((screen.getByLabelText("Vision model ID") as HTMLInputElement).value).toBe("");
    fireEvent.click(screen.getByLabelText("Close"));
    fireEvent.click(screen.getByText("Ollama"));
    await screen.findByDisplayValue("http://localhost:11434/v1");
    expect(screen.getByDisplayValue("qwen2.5vl:7b")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Close"));

    // Switch to Safety & privacy tab
    fireEvent.click(screen.getByText("Safety & privacy"));
    expect(screen.getByRole("heading",{name:"Safety & privacy"})).toBeTruthy();
    expect(screen.getByText(/Saved screenshots are unencrypted/)).toBeTruthy();
    expect(screen.getByText("Review Run History")).toBeTruthy();
    expect(screen.getByText("Double-Esc Killswitch")).toBeTruthy();
  });

  it("can capture a Windows Screen + UIA snapshot in preview mode", async () => {
    render(<App />);
    fireEvent.click(await screen.findByText("Skip to Mission Control"));

    await waitFor(() => {
      expect(screen.getByText("Snapshot")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Snapshot"));

    await waitFor(() => {
      expect(screen.getByText("Address and search bar")).toBeTruthy();
    });
  });
});


it("loads the first-run example for review without running it",async()=>{
  render(<App/>);
  const button=await screen.findByRole("button",{name:"Load offline demo"});
  fireEvent.click(button);
  await screen.findByDisplayValue("Show me a control in the current window");
  expect(screen.getByText("Setup guide")).toBeTruthy();
  fireEvent.click(screen.getByText("Setup guide"));
  expect(screen.getByText("Load offline demo")).toBeTruthy();
});

it("labels reminders as local and does not start a desktop run",async()=>{
  render(<App/>);
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  fireEvent.change(await screen.findByLabelText("Task"),{target:{value:"remind me in 5 minutes to stretch"}});
  expect(screen.getByText(/Local reminder · no AI request/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Set local reminder"}));
  expect(await screen.findByText(/stretch ·/)).toBeTruthy();
  expect(screen.queryByText("Stop (Esc x2)")).toBeNull();
});

it("keeps first launch separate from task execution and remembers dismissal",async()=>{
  const view=render(<App/>);
  await screen.findByText("Welcome to OpenSkydive");
  expect(screen.queryByLabelText("Task")).toBeNull();
  expect(screen.queryByText("demo:scripted")).toBeNull();
  expect(screen.queryByText("Killswitch")).toBeNull();
  fireEvent.click(screen.getByText("Choose your AI"));
  fireEvent.click(await screen.findByText("Back to setup"));
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  await screen.findByLabelText("Task");
  view.unmount();
  render(<App/>);
  await screen.findByLabelText("Task");
  expect(screen.queryByText("Welcome to OpenSkydive")).toBeNull();
});

it("reopening the guide preserves completion across restart",async()=>{
  const first=render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"))
  fireEvent.click(await screen.findByText("Setup guide"))
  expect(await screen.findByText("Back to Mission Control")).toBeTruthy()
  first.unmount()
  render(<App/>)
  expect(await screen.findByLabelText("Task")).toBeTruthy()
})
