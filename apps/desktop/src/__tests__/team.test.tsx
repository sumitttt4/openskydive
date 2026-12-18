import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, fireEvent, waitFor, act } from "@testing-library/react";
import { api } from "../tauriApi";
import { App } from "../App";

afterEach(()=>{cleanup();localStorage.clear();vi.restoreAllMocks()});

async function setup(modelSpec="opencode:opencode/model-free"){
  const settings=await api.getSettings();
  vi.spyOn(api,"getSettings").mockResolvedValue({...settings,agent:{
    ...settings.agent,mode:"target_app",modelSpec
  }});
  const plan=vi.spyOn(api,"teamPlan").mockResolvedValue(["Find draft","Send draft"]);
  const run=vi.spyOn(api,"agentStartRun").mockResolvedValue("team-run");
  render(<App/>);
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  fireEvent.click(await screen.findByText("Team mode off"));
  fireEvent.change(screen.getByLabelText("Task"),{target:{value:"Find the draft"}});
  await screen.findByText(/msedge.exe/i,{selector:"option"});
  const select=()=>fireEvent.change(screen.getByLabelText("Target window"),{target:{value:"1001"}});
  const submit=()=>fireEvent.click(screen.getByText("Plan task"));
  return {plan,run,select,submit};
}

it("requires a window and sends only the edited plan after review",async()=>{
  const {plan,run,select,submit}=await setup();
  submit();
  expect(plan).not.toHaveBeenCalled();
  select();submit();
  await screen.findByLabelText("Step 1");
  expect(plan).toHaveBeenCalledWith("opencode/model-free","Find the draft");
  expect(run).not.toHaveBeenCalled();
  fireEvent.click(screen.getByLabelText("Remove step 2"));
  fireEvent.change(screen.getByLabelText("Step 1"),{target:{value:"Locate draft only"}});
  fireEvent.click(screen.getByText("Start reviewed plan"));
  await waitFor(()=>expect(run).toHaveBeenCalledOnce());
  const [request,team]=run.mock.calls[0];
  expect(team).toBe(true);
  expect(request.targetHwnd).toBe(1001);
  expect(request.task).toContain("Locate draft only");
  expect(request.task).not.toContain("Send draft");
});

it("ignores a late plan after the user changes the task",async()=>{
  const {plan,run,select,submit}=await setup();
  let resolve!:(steps:string[])=>void;
  plan.mockImplementation(()=>new Promise(r=>{resolve=r}));
  select();submit();
  fireEvent.change(screen.getByLabelText("Task"),{target:{value:"Different task"}});
  await act(async()=>resolve(["Old plan"]));
  expect(screen.queryByLabelText("Step 1")).toBeNull();
  expect(run).not.toHaveBeenCalled();
});

it("preserves the Claude CLI route through planning and operator handoff",async()=>{
  const {plan,run,select,submit}=await setup("claude-cli:sonnet");
  select();submit();
  await screen.findByLabelText("Step 1");
  expect(plan).toHaveBeenCalledWith("claude-cli:sonnet","Find the draft");
  fireEvent.click(screen.getByLabelText("Remove step 2"));
  fireEvent.click(screen.getByText("Start reviewed plan"));
  await waitFor(()=>expect(run).toHaveBeenCalledOnce());
  const [request,team]=run.mock.calls[0];
  expect(team).toBe(true);
  expect(request.provider.modelSpec).toBe("claude-cli:sonnet");
  expect(request.provider.apiKey).toBe("");
});

it("keeps Guide scoped to one chosen window without team execution or desktop attachments", async () => {
  const settings = await api.getSettings();
  vi.spyOn(api, "getSettings").mockResolvedValue({
    ...settings, agent: {...settings.agent, mode: "guide", modelSpec: "opencode:opencode/model-free"}
  });
  const run = vi.spyOn(api, "agentStartRun").mockResolvedValue("guide-run");
  render(<App/>);
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  expect(screen.queryByText("Show me")).toBeNull();
  expect(screen.queryByText("Team mode off")).toBeNull();
  expect(screen.queryByText(/Save a local screenshot/)).toBeNull();
  fireEvent.change(screen.getByLabelText("Task"), {target: {value: "Where is search?"}});
  const show = await screen.findByText("Show me");
  fireEvent.click(show);
  expect(run).not.toHaveBeenCalled();
  await screen.findByText(/msedge.exe/i, {selector: "option"});
  fireEvent.change(screen.getByLabelText("Target window"), {target: {value: "1001"}});
  fireEvent.click(show);
  await waitFor(() => expect(run).toHaveBeenCalledWith(
    expect.objectContaining({mode: "guide", targetHwnd: 1001}), false
  ));
});

it("ties a background hint to the selected Guide process and clears it on target change",async()=>{
  const settings=await api.getSettings()
  vi.spyOn(api,"getSettings").mockResolvedValue({...settings,agent:{
    ...settings.agent,mode:"guide",modelSpec:"opencode:opencode/model-free"
  }})
  const run=vi.spyOn(api,"agentStartRun").mockResolvedValue("hint")
  render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  await screen.findByText(/msedge.exe/i,{selector:"option"})
  const target=screen.getByLabelText("Target window")
  fireEvent.change(target,{target:{value:"1001"}})
  const option=screen.getByLabelText(/Background hint/)
  fireEvent.click(option)
  fireEvent.change(screen.getByLabelText("Task"),{target:{value:"Find search"}})
  fireEvent.click(screen.getByText("Get hint"))
  await waitFor(()=>expect(run).toHaveBeenCalledWith(expect.objectContaining({
    mode:"guide",targetHwnd:1001,background:expect.objectContaining({pid:42,hwnd:1001})
  }),false))
  fireEvent.change(target,{target:{value:"1002"}})
  expect((option as HTMLInputElement).checked).toBe(false)
})
