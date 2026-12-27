import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react"
import {afterEach,expect,it,vi} from "vitest"
import {App} from "../App"
import {briefing,completed,emptyDay,followup,needsRecipient,nextDay} from "../day"
import {StandbyHealth} from "../standbyHealth"
import {api} from "../tauriApi"
import {afterWake,voiceControl} from "../wakeName"
import {parseSharedRoutine,Routines} from "../components/Routines"
import {invoke} from "@tauri-apps/api/core"
import {useBook} from "../assistant"
import {DayPanel} from "../components/DayPanel"
import type {AgentStatusEvent} from "../types"

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}))
afterEach(()=>{cleanup();localStorage.clear();vi.useRealTimers();vi.unstubAllGlobals();vi.restoreAllMocks();vi.mocked(invoke).mockReset()})

it("matches Hindi and mixed-language wake phrases only at the start",()=>{
  expect(afterWake("हे स्काई डाइव, क्रोम खोलो।","Skydive")).toBe("क्रोम खोलो।")
  expect(afterWake("हे जार्विस, Chrome kholo","Jarvis")).toBe("Chrome kholo")
  expect(afterWake("हे जार्विस, Chrome kholo","Skydive")).toBeNull()
  expect(afterWake("उसने कहा हे स्काईडाइव","Jarvis")).toBeNull()
  expect(voiceControl("सुनना बंद करो।")).toBe("stop listening")
  expect(voiceControl("kaam rok do")).toBe("stop task")
  expect(voiceControl("type ruko")).toBe("type ruko")
})

it("keeps only opted-in completed Drive results and counts each run once",()=>{
  const event={runId:"one",mode:"drive",phase:"completed",appExe:"NOTEPAD.EXE",task:"draft a reply",message:"A draft"} as AgentStatusEvent
  expect(completed(emptyDay,event,"a")).toBe(emptyDay)
  const enabled={...emptyDay,remember:true}
  expect(completed(enabled,{...event,phase:"error"},"a")).toBe(enabled)
  expect(completed(enabled,{...event,mode:"dry_run"},"a")).toBe(enabled)
  const book=completed(enabled,event,"a")
  expect(completed(book,event,"a")).toBe(book)
  expect(book.apps).toEqual({"notepad.exe":1})
  expect(book.recent[0]).toMatchObject({scope:"a",reply:"A draft"})
  expect(followup("Now send that to him.")).toBe(true)
  expect(needsRecipient("Now send that to him.")).toBe(true)
  expect(needsRecipient("Send that to John")).toBe(false)
  expect(followup("Now make it shorter")).toBe(true)
})

it("pairs early and late execution events, even across runs, and bounds p95",()=>{
  const health=new StandbyHealth()
  health.executed("a",900)
  health.submitted("a",200)
  health.submitted("b",700)
  health.executed("other",850)
  health.executed("b",1100)
  expect(health.report()).toMatchObject({n:2,p95:700})
  for(let i=0;i<50;i++){
    health.submitted(String(i),1000)
    health.executed(String(i),1001+i)
  }
  expect(health.report()).toMatchObject({n:50,p95:48})
  expect(health.exportReport()).not.toContain("other")
  expect(JSON.parse(health.exportReport()).recentSpeechEndToLocalStepMs).toHaveLength(50)
})

it("rolls a daily time forward without replaying missed days and limits the briefing to today",()=>{
  const now=new Date(2026,6,21,9).getTime()
  const due=nextDay(new Date(2026,6,2,8,30).getTime(),now)
  expect(due).toBe(new Date(2026,6,22,8,30).getTime())
  const result=briefing({...emptyDay,reminders:[
    {id:"a",title:"tomorrow",daily:false,due},
    {id:"b",title:"call Sam",daily:false,due:now+60000},
  ]},1,now)
  expect(result).toMatch(/1 reminder .*1 interrupted task.*call Sam/)
  expect(result).not.toContain("tomorrow")
})

it("requires explicit review to import one plain routine, with no metadata or scheduled code",()=>{
  expect(parseSharedRoutine(JSON.stringify({phrase:"Start",steps:["Open Word"],auto:true}))).toEqual({phrase:"Start",steps:["Open Word"]})
  for(const steps of [[],[""],["a\nb"],["a".repeat(301)],Array(13).fill("hi"),[42]]){
    expect(()=>parseSharedRoutine(JSON.stringify({phrase:"Start",steps}))).toThrow()
  }
})

it("records app transitions into an editable routine without running or saving them",async()=>{
  vi.useFakeTimers()
  vi.mocked(invoke).mockResolvedValueOnce("Notepad").mockResolvedValueOnce("Notepad").mockResolvedValueOnce("Paint")
  const run=vi.fn(),save=vi.fn()
  render(<Routines routines={[]} save={save} run={run}/>)
  fireEvent.click(screen.getByText("Add routine"))
  fireEvent.click(screen.getByText("Demonstrate app switches"))
  await act(async()=>vi.advanceTimersByTimeAsync(1100))
  fireEvent.click(screen.getByText("Stop recording apps"))
  await act(async()=>vi.advanceTimersByTimeAsync(1200))
  expect((screen.getByLabelText("Do this, one step per line") as HTMLTextAreaElement).value).toBe("Open Notepad\nOpen Paint")
  expect(invoke).toHaveBeenCalledTimes(3)
  expect(save).not.toHaveBeenCalled()
  expect(run).not.toHaveBeenCalled()
})

it("runs only the first queued task, keeps the rest, and never submits an ambiguous send",async()=>{
  const start=vi.spyOn(api,"agentStartRun").mockResolvedValue("run")
  render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"))
  fireEvent.click(screen.getByRole("button",{name:"Assistant"}))
  for(const text of ["Open Notepad","Open Paint"]){
    fireEvent.change(screen.getByLabelText("Task to queue"),{target:{value:text}})
    fireEvent.click(screen.getByText("Add to queue"))
  }
  expect(start).not.toHaveBeenCalled()
  fireEvent.click(screen.getByText("Run next"))
  await waitFor(()=>expect(start).toHaveBeenCalledOnce())
  expect(start.mock.calls[0][0].task).toBe("Open Notepad")
  await waitFor(()=>expect(screen.getByText("1. Open Paint")).toBeTruthy())
  fireEvent.change(screen.getByLabelText("Task"),{target:{value:"Now send that to him."}})
  fireEvent.click(screen.getByRole("button",{name:"Preview"}))
  expect(screen.getByText(/Name the recipient/)).toBeTruthy()
  expect(start).toHaveBeenCalledOnce()
})

it("restores a queue and a due automation from encrypted storage without auto-running queued input",async()=>{
  vi.stubGlobal("__TAURI_INTERNALS__",{invoke})
  const raw=JSON.stringify({pending:[{id:"q",text:"Open Chrome",mode:"drive",scope:"a"}],schedules:[{kind:"note",due:Date.now()-1000}]})
  vi.mocked(invoke).mockImplementation(async cmd=>cmd==="daily_note"?"Created daily notes.":raw)
  function Harness(){
    const a=useBook()
    return <DayPanel a={a} scope="a" draft="" load={vi.fn()} enqueue={vi.fn()} unfinished={0} busy={false} read={vi.fn()} drive next={vi.fn()}/>
  }
  const view=render(<Harness/>)
  expect(await screen.findByText("1. Open Chrome")).toBeTruthy()
  expect(await screen.findByText("Created daily notes.")).toBeTruthy()
  view.rerender(<Harness/>)
  expect(vi.mocked(invoke).mock.calls.filter(([c])=>c==="daily_note")).toHaveLength(1)
  expect(vi.mocked(invoke).mock.calls.every(([cmd])=>["assistant_store","daily_note"].includes(cmd))).toBe(true)
})
