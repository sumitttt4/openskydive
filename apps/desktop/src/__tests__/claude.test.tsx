import {it,expect,vi,afterEach} from "vitest"
import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react"
import {Providers,validateAccount} from "../components/Providers"
import * as runtime from "../tauriApi"
afterEach(()=>{cleanup();localStorage.clear();vi.restoreAllMocks()})
const config={modelSpec:"claude-cli:haiku",apiKey:"",baseUrl:""}
function open(){
  vi.spyOn(runtime,"isTauriRuntime").mockReturnValue(true)
  const apply=vi.fn().mockResolvedValue(undefined)
  render(<Providers current={{modelSpec:"demo:scripted",apiKey:"",baseUrl:""}} busy={false} apply={apply} done={()=>{}} onboarding/>)
  fireEvent.click(screen.getByText("Claude CLI"))
  return apply
}
it("keeps interactive login separate from billing and planner selection",async()=>{
  const launch=vi.spyOn(runtime.api,"openClaudeTerminal").mockResolvedValue(undefined)
  const check=vi.spyOn(runtime.api,"agentTestProvider")
  const apply=open()
  fireEvent.click(screen.getByText(/Open Claude Code ↗/))
  await screen.findByText(/Terminal launched/)
  expect(launch).toHaveBeenCalledOnce()
  expect(check).not.toHaveBeenCalled()
  expect(apply).not.toHaveBeenCalled()
  expect((screen.getByText("Save as default") as HTMLButtonElement).disabled).toBe(true)
})
it("requires a new test when switching CLI models and never stores the environment key",async()=>{
  const check=vi.spyOn(runtime.api,"agentTestProvider").mockResolvedValue("Connected")
  const apply=open()
  fireEvent.click(screen.getByText(/Test connection · API billing/))
  await screen.findByText("Connected successfully")
  fireEvent.change(screen.getByLabelText(/Claude model/),{target:{value:"haiku"}})
  expect((screen.getByText("Save as default") as HTMLButtonElement).disabled).toBe(true)
  fireEvent.click(screen.getByText(/Test connection · API billing/))
  await screen.findByText("Connected successfully")
  expect(check).toHaveBeenLastCalledWith(config)
  fireEvent.click(screen.getByText("Save as default"))
  await waitFor(()=>expect(apply).toHaveBeenCalledWith(config))
})
it("rejects injected flags, inline credentials and server overrides",()=>{
  const account={id:"1",name:"Claude CLI",...config}
  for(const change of [{modelSpec:"claude-cli:--help"},{apiKey:"secret"},{baseUrl:"http://localhost"}])
    expect(validateAccount({...account,...change})).toBeTruthy()
})
