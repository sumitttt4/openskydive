import { afterEach, describe, expect, vi, it } from "vitest";
import { act, cleanup, render, screen, fireEvent, waitFor } from "@testing-library/react";
import { App } from "../App";
import * as runtime from "../tauriApi";

afterEach(() => { cleanup(); localStorage.clear(); });

describe("OpenSkydive Windows Desktop UI", () => {
  it("renders Mission Control in Dry-Run mode by default and switches tabs", async () => {
    render(<App />);
    fireEvent.click(await screen.findByText("Skip to Mission Control"));

    await waitFor(() => {
      expect(screen.getByRole("heading", {name:"Mission Control"})).toBeTruthy();
    });

    expect(screen.getByText("OpenSkydive")).toBeTruthy();
    expect(screen.getByLabelText("Control mode").getAttribute("data-mode")).toBe("dry_run");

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
  const button=await screen.findByRole("button",{name:"See an example"});
  fireEvent.click(button);
  await screen.findByDisplayValue("Show me a control in the current window");
  expect(screen.getByText("Setup guide")).toBeTruthy();
  fireEvent.click(screen.getByText("Setup guide"));
  expect(screen.getByText("See an example")).toBeTruthy();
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

it("keeps first launch separate from task execution and remembers an explicit startup opt-out",async()=>{
  const view=render(<App/>);
  await screen.findByRole("heading",{name:/Let go of/});
  expect(screen.queryByLabelText("Task")).toBeNull();
  expect(screen.queryByText("demo:scripted")).toBeNull();
  expect(screen.queryByText("Killswitch")).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Connect"}));
  expect(await screen.findByRole("heading",{name:"Choose your AI"})).toBeTruthy();
  fireEvent.click(screen.getByText("Back"));
  fireEvent.click(screen.getByLabelText("Show this when OpenSkydive starts"));
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  await screen.findByLabelText("Task");
  view.unmount();
  render(<App/>);
  await screen.findByLabelText("Task");
  expect(screen.queryByRole("heading",{name:/Let go of/})).toBeNull();
});

it("reopening the guide preserves completion across restart",async()=>{
  const first=render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"))
  fireEvent.click(await screen.findByText("Setup guide"))
  expect(await screen.findByText("Back to Mission Control")).toBeTruthy()
  first.unmount()
  const restart=render(<App/>)
  expect(await screen.findByRole("heading",{name:/Let go of/})).toBeTruthy()
  fireEvent.click(screen.getByLabelText("Show this when OpenSkydive starts"))
  restart.unmount()
  render(<App/>)
  expect(await screen.findByLabelText("Task")).toBeTruthy()
})

it("opens Welcome from the logo without losing the task draft",async()=>{
  render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"))
  fireEvent.change(screen.getByLabelText("Task"),{target:{value:"Open Notepad"}})
  fireEvent.click(screen.getByLabelText("Open Welcome"))
  fireEvent.click(await screen.findByText("Back to Mission Control"))
  expect(await screen.findByDisplayValue("Open Notepad")).toBeTruthy()
})

it("returns to Welcome on an idle tray reopen and protects an unfinished draft",async()=>{
  let reopen=()=>{};
  const spy=vi.spyOn(runtime,"listenEvent").mockImplementation(async(event,handler)=>{
    if(event==="dashboard://reopen")reopen=()=>handler(null as never);
    return ()=>{};
  });
  try {
    render(<App/>);
    fireEvent.click(await screen.findByText("Skip to Mission Control"));
    act(()=>reopen());
    fireEvent.click(await screen.findByText("Back to Mission Control"));
    fireEvent.change(screen.getByLabelText("Task"),{target:{value:"My draft"}});
    act(()=>reopen());
    expect(screen.getByDisplayValue("My draft")).toBeTruthy();
  } finally {spy.mockRestore()}
});

it("opens Welcome from the logo and the assistant from Ask",async()=>{
  render(<App/>);
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  expect(screen.queryByLabelText("Back")).toBeNull();
  fireEvent.click(screen.getByLabelText("Open Welcome"));
  expect(screen.getByRole("heading",{name:/Let go of/})).toBeTruthy();
  fireEvent.click(screen.getByText("Back to Mission Control"));
  fireEvent.click(screen.getByRole("button",{name:"Ask"}));
  expect(screen.getByRole("navigation").querySelector('[aria-current]')?.textContent).toBe("Assistant");
});

it("finishes first-run setup on one screen",async()=>{
  render(<App/>);
  await screen.findByRole("heading",{name:/Let go of/});
  expect(screen.getByText("Choose your AI")).toBeTruthy();
  expect(screen.getByText("Voice is ready")).toBeTruthy();
  // The offline demo cannot act on the desktop, so it starts in Show me first.
  fireEvent.click(screen.getByRole("button",{name:/Start with the offline demo/}));
  expect(await screen.findByLabelText("Task")).toBeTruthy();
  expect(screen.getByLabelText("Control mode").getAttribute("data-mode")).toBe("dry_run");
});

it("downloads the speech model without leaving setup",async()=>{
  const models=await runtime.api.listModels();
  const list=vi.spyOn(runtime.api,"listModels").mockResolvedValueOnce(models.map(m=>({...m,installed:false})));
  const download=vi.spyOn(runtime.api,"downloadModel").mockImplementation(async id=>({...models.find(m=>m.id===id)!,installed:true}));
  try{
  render(<App/>);
  await screen.findByRole("heading",{name:/Let go of/});
  fireEvent.click(screen.getByRole("button",{name:"Download"}));
  expect(await screen.findByText("Voice is ready")).toBeTruthy();
  expect(download).toHaveBeenCalledWith("parakeet-tdt-v3");
  expect(screen.getByRole("heading",{name:/Let go of/})).toBeTruthy();
  }finally{list.mockRestore();download.mockRestore()}
});
