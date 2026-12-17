import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, fireEvent, waitFor } from "@testing-library/react";
import * as runtime from "../tauriApi";
import { Providers, validateAccount } from "../components/Providers";
import { App } from "../App";

afterEach(()=>{cleanup(); localStorage.clear(); vi.restoreAllMocks()});
const account={id:"test",name:"OpenCode",modelSpec:"opencode:opencode/test-free",apiKey:"",baseUrl:""};
it("rejects paid or keyed OpenCode configurations",()=>{
  expect(validateAccount(account)).toBe("");
  expect(validateAccount({...account,apiKey:"secret"})).toBeTruthy();
  expect(validateAccount({...account,modelSpec:"opencode:opencode/paid"})).toBeTruthy();
});
it("tests OpenCode before saving the free model",async()=>{
  vi.spyOn(runtime,"isTauriRuntime").mockReturnValue(true);
  vi.spyOn(runtime.api,"openCodeModels").mockResolvedValue(["opencode/test-free"]);
  vi.spyOn(runtime.api,"agentTestProvider").mockResolvedValue("Connected successfully");
  const apply=vi.fn().mockResolvedValue(undefined);
  render(<Providers current={{modelSpec:"demo:scripted",apiKey:"",baseUrl:""}} busy={false} apply={apply} done={()=>{}} onboarding/>);
  fireEvent.click(screen.getByText("OpenCode"));
  fireEvent.click(screen.getByText("Connect OpenCode"));
  await screen.findByText("opencode/test-free");
  expect((screen.getByText("Save as default") as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(screen.getByText("Test connection"));
  await screen.findByText("Connected successfully");
  fireEvent.click(screen.getByText("Save as default"));
  await waitFor(()=>expect(apply).toHaveBeenCalledWith({modelSpec:account.modelSpec,apiKey:"",baseUrl:""}));
});
it("offers retry when native settings fail",async()=>{
  const settings=vi.spyOn(runtime.api,"getSettings").mockRejectedValueOnce(new Error("offline"));
  render(<App/>);
  fireEvent.click(await screen.findByText("Retry"));
  await waitFor(()=>expect(settings).toHaveBeenCalledTimes(2));
  await waitFor(()=>expect(screen.queryByText("Retry")).toBeNull());
});
it("records and stops a draft without executing the transcript",async()=>{
  const {act}=await import("@testing-library/react");
  const events=new Map<string,(value:unknown)=>void>();
  vi.spyOn(runtime,"listenEvent").mockImplementation(async (name,fn)=>{
    events.set(name,fn as (value:unknown)=>void);
    return ()=>{events.delete(name)};
  });
  vi.spyOn(runtime,"isTauriRuntime").mockReturnValue(true);
  const start=vi.spyOn(runtime.api,"startManualRecording").mockResolvedValue(undefined);
  const stop=vi.spyOn(runtime.api,"stopManualRecording").mockResolvedValue(undefined);
  const run=vi.spyOn(runtime.api,"agentStartRun");
  render(<App/>);
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  fireEvent.change(await screen.findByLabelText("Task"),{target:{value:"Open GitHub"}});
  fireEvent.click(await screen.findByText("Speak"));
  expect(start).toHaveBeenCalledOnce();
  act(()=>events.get("dictation://status")?.({phase:"listening"}));
  fireEvent.click(screen.getByText("Stop recording"));
  expect(stop).toHaveBeenCalledOnce();
  act(()=>{
    events.get("dictation://draft")?.("Find the search box");
    events.get("dictation://status")?.({phase:"idle"});
  });
  expect(screen.getByDisplayValue("Find the search box")).toBeTruthy();
  fireEvent.click(screen.getByText("Restore previous draft"));
  expect(screen.getByDisplayValue("Open GitHub")).toBeTruthy();
  expect(run).not.toHaveBeenCalled();
});
