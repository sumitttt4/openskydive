import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, fireEvent, waitFor } from "@testing-library/react";
import * as runtime from "../tauriApi";
import { Providers } from "../components/Providers";

afterEach(()=>{cleanup(); localStorage.clear(); vi.restoreAllMocks()});
const handle="oauth:12345678-1234-4234-8234-123456789abc";
const click=(name:string)=>fireEvent.click(screen.getByText(name));
function setup(){
  vi.spyOn(runtime,"isTauriRuntime").mockReturnValue(true);
  vi.spyOn(runtime.api,"providerCatalog").mockImplementation(async vendor=>[
    {id:"vision",label:vendor==="chatgpt"?"Plan model":"Local model"}
  ]);
  const apply=vi.fn().mockResolvedValue(undefined);
  render(<Providers current={{modelSpec:"demo:scripted",apiKey:"",baseUrl:""}} busy={false} apply={apply} done={()=>{}} onboarding/>);
  return apply;
}
it("saves only the plan reference and selected model",async()=>{
  const apply=setup();
  vi.spyOn(runtime.api,"signIn").mockResolvedValue(handle);
  click("ChatGPT"); click("Continue with ChatGPT");
  fireEvent.click(await screen.findByText("Plan model"));
  click("Save as default");
  await waitFor(()=>expect(apply).toHaveBeenCalledWith({modelSpec:"chatgpt:vision",apiKey:handle,baseUrl:""}));
});
it("cancels without selecting a paid fallback",async()=>{
  const apply=setup();
  vi.spyOn(runtime.api,"signIn").mockImplementation(()=>new Promise(()=>{}));
  vi.spyOn(runtime.api,"cancelSignIn").mockResolvedValue(undefined);
  click("ChatGPT"); click("Continue with ChatGPT"); click("Cancel sign-in");
  await screen.findByText("Sign-in cancelled.");
  expect(runtime.api.cancelSignIn).toHaveBeenCalledOnce();
  expect(apply).not.toHaveBeenCalled();
});
it("discovers both local servers",async()=>{
  setup();
  await waitFor(()=>expect(runtime.api.providerCatalog).toHaveBeenCalledWith("lmstudio"));
  expect(runtime.api.providerCatalog).toHaveBeenCalledWith("ollama");
});
it("can bypass the Windows handler and discard a private link on cancellation",async()=>{
  setup();
  const link="https://auth.openai.com/api/accounts/authorize?state=private";
  vi.spyOn(runtime.api,"signIn").mockImplementation(async(_,__,manual,show)=>{
    if(manual)show(link);
    return new Promise<string>(()=>{});
  });
  vi.spyOn(runtime.api,"cancelSignIn").mockResolvedValue(undefined);
  click("ChatGPT"); click("Manual browser sign-in");
  expect(await screen.findByDisplayValue(link)).toBeTruthy();
  expect(JSON.stringify(localStorage)).not.toContain(link);
  click("Cancel sign-in");
  await screen.findByText("Sign-in cancelled.");
  expect(screen.queryByDisplayValue(link)).toBeNull();
});

it("uses browser sign-in from onboarding without a Codex installation",async()=>{
  vi.spyOn(runtime.api,"installedAgents").mockResolvedValue([]);
  const codex=vi.spyOn(runtime.api,"codexLogin");
  const login=vi.spyOn(runtime.api,"signIn").mockResolvedValue(handle);
  setup();
  expect(screen.queryByText("Codex CLI")).toBeNull();
  click("Sign in with ChatGPT");
  click("Continue with ChatGPT");
  await screen.findByText("Plan model");
  expect(login).toHaveBeenCalledWith("chatgpt",undefined,false,expect.any(Function));
  expect(codex).not.toHaveBeenCalled();
});

it("keeps provider error payloads out of the dialog",async()=>{
  setup();
  vi.spyOn(runtime.api,"signIn").mockRejectedValue(new Error("HTTP 429 <html>private url and internal details</html>"));
  click("ChatGPT");click("Continue with ChatGPT");
  const alert=await screen.findByRole("alert",{hidden:true});
  expect(alert.textContent).toContain("Usage limit");
  expect(document.body.textContent).not.toContain("internal details");
  expect(screen.getByText("Continue with ChatGPT")).toBeTruthy();
});

it("discovers Gemini models only on request and clears choices on key change",async()=>{
  const apply=setup();
  click("Connect Gemini");
  const key=screen.getByLabelText(/^API key/);
  fireEvent.change(key,{target:{value:"example-key"}});
  expect(runtime.api.providerCatalog).not.toHaveBeenCalledWith("gemini","example-key");
  click("Find Gemini models");
  const list=await screen.findByLabelText("Available Gemini models");
  expect(runtime.api.providerCatalog).toHaveBeenCalledWith("gemini","example-key");
  fireEvent.change(list,{target:{value:"vision"}});
  expect(screen.getByDisplayValue("vision")).toBeTruthy();
  fireEvent.change(key,{target:{value:"new-key"}});
  expect(screen.queryByLabelText("Available Gemini models")).toBeNull();
  expect(JSON.stringify(localStorage)).not.toContain("example-key");
  expect(apply).not.toHaveBeenCalled();
});

it("selects a Gemini model advertised by Antigravity without an API key",async()=>{
  const apply=setup();
  vi.mocked(runtime.api.providerCatalog).mockResolvedValue([{id:"google/gemini-flash",label:"Gemini Flash"}]);
  vi.spyOn(runtime.api,"agentTestProvider").mockResolvedValue("Connected");
  click("Connect Antigravity");
  click("Find Antigravity models");
  await screen.findByText("Gemini Flash");
  fireEvent.change(screen.getByLabelText("Antigravity model"),{target:{value:"google/gemini-flash"}});
  expect(screen.queryByLabelText(/^API key/)).toBeNull();
  click("Test connection");
  await screen.findByText("Connected successfully");
  click("Save as default");
  await waitFor(()=>expect(apply).toHaveBeenCalledWith({modelSpec:"acp:antigravity/google/gemini-flash",apiKey:"",baseUrl:""}));
});

it("tests Swooplet only on explicit request without a custom endpoint",async()=>{
  setup();
  const probe=vi.spyOn(runtime.api,"agentTestProvider").mockResolvedValue("Loaded");
  click("Swooplet");
  expect(screen.queryByLabelText("Server URL")).toBeNull();
  expect(probe).not.toHaveBeenCalled();
  click("Test connection");
  await waitFor(()=>expect(probe).toHaveBeenCalledWith({modelSpec:"swooplet:omni-2b",apiKey:"",baseUrl:""}));
});
