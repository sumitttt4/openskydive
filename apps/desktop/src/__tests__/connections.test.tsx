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
