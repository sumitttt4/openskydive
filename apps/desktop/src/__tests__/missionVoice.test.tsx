import {afterEach,expect,it,vi} from "vitest"
import {act,cleanup,fireEvent,render,screen,within} from "@testing-library/react"
import {App} from "../App"
import * as runtime from "../tauriApi"

afterEach(()=>{cleanup();localStorage.clear();vi.restoreAllMocks()})

async function dashboard(){
  const handlers=new Map<string,(data:unknown)=>void>()
  vi.spyOn(runtime,"listenEvent").mockImplementation(async (name,handler)=>{
    handlers.set(name,handler as (data:unknown)=>void)
    return ()=>{handlers.delete(name)}
  })
  render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"))
  return (event:string,data:unknown)=>act(()=>handlers.get(event)?.(data))
}

it("shows the partial, actual meter time, and cancel without replacing typed text",async()=>{
  const emit=await dashboard()
  const cancel=vi.spyOn(runtime.api,"cancelVoice").mockResolvedValue(undefined)
  fireEvent.change(screen.getByLabelText("Task"),{target:{value:"Keep this"}})
  emit("dictation://status",{phase:"listening",message:"Review",partialText:"Open Chrome"})
  emit("dictation://rms",{elapsedMs:81000,bars:[.6,.9]})
  expect(screen.getByText("1:21")).toBeTruthy()
  expect(screen.getByText("Open Chrome").closest("p")).toBeTruthy()
  expect(screen.queryByText("Preview")).toBeNull()
  fireEvent.click(screen.getByRole("button",{name:"Cancel"}))
  expect(cancel).toHaveBeenCalledOnce()
  emit("dictation://status",{phase:"idle"})
  expect(screen.getByDisplayValue("Keep this")).toBeTruthy()
  expect(screen.queryByText("Open Chrome")).toBeNull()
})

it("keeps stale drafts out of transcription and allows stopping",async()=>{
  const emit=await dashboard()
  const cancel=vi.spyOn(runtime.api,"cancelVoice").mockResolvedValue(undefined)
  fireEvent.change(screen.getByLabelText("Task"),{target:{value:"Old words"}})
  emit("dictation://status",{phase:"transcribing",message:"Loading speech model"})
  expect(screen.queryByDisplayValue("Old words")).toBeNull()
  expect(screen.getByText("Loading speech model")).toBeTruthy()
  fireEvent.click(screen.getByRole("button",{name:"Stop"}))
  expect(cancel).toHaveBeenCalledOnce()
})

it("puts a failed step first, replaces its pending row, and clears it on the next run",async()=>{
  const emit=await dashboard()
  const step={runId:"a",stepIndex:1,status:"executed",label:"Click search"}
  emit("agent://step",step)
  emit("agent://step",{...step,stepIndex:2,status:"awaiting_confirm",label:"Type text"})
  emit("agent://step",{...step,stepIndex:2,status:"error",label:"Type text"})
  emit("agent://status",{runId:"a",phase:"error",elapsedMs:200,message:"Nothing was typed."})
  const list=screen.getByRole("region",{name:/Steps, newest/})
  expect(list.querySelectorAll("details")).toHaveLength(2)
  expect(within(list).getByText("Type text").closest("details")).toBe(list.firstElementChild)
  expect(screen.getAllByText("Nothing was typed.")).toHaveLength(1)
  emit("agent://status",{runId:"b",phase:"planning",elapsedMs:0,message:"Planning"})
  expect(screen.queryByText("Click search")).toBeNull()
})

const savedRun={id:"partial",createdAt:"2026-12-27",task:"Organize the draft",mode:"drive" as const,
  modelSpec:"openai:gpt-4.1-mini",status:"interrupted",summary:"Interrupted",stepsCount:4,durationMs:300,appExe:"notepad.exe",resumable:true}

it("offers a saved task after restart without running until explicitly continued",async()=>{
  const settings=await runtime.api.getSettings()
  vi.spyOn(runtime.api,"getSettings").mockResolvedValue({...settings,agent:{...settings.agent,mode:"drive",modelSpec:savedRun.modelSpec}})
  vi.spyOn(runtime.api,"agentListRuns").mockResolvedValue([savedRun])
  const start=vi.spyOn(runtime.api,"agentStartRun").mockResolvedValue("next")
  await dashboard()
  const resume=await screen.findByRole("button",{name:"Continue task"})
  expect(start).not.toHaveBeenCalled()
  await act(async()=>fireEvent.click(resume))
  expect(start).toHaveBeenCalledOnce()
  expect(start.mock.calls[0][0]).toMatchObject({task:savedRun.task,resumeId:"partial",mode:"drive",targetHwnd:null})
})

it("does not forward a saved task to a different provider",async()=>{
  vi.spyOn(runtime.api,"agentListRuns").mockResolvedValue([savedRun])
  const start=vi.spyOn(runtime.api,"agentStartRun").mockResolvedValue("next")
  await dashboard()
  fireEvent.click(await screen.findByRole("button",{name:"Continue task"}))
  expect(screen.getByText(/Choose Do it for me and the original provider/)).toBeTruthy()
  expect(start).not.toHaveBeenCalled()
})
