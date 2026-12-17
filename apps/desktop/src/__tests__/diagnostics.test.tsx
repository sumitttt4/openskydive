import {afterEach,it,expect,vi} from "vitest"
import {cleanup,render,screen,fireEvent,waitFor,act} from "@testing-library/react"
import {Diagnostics,safeReport} from "../components/Diagnostics"
import {Providers} from "../components/Providers"
import * as runtime from "../tauriApi"

afterEach(()=>{cleanup();localStorage.clear();vi.restoreAllMocks()})
async function setup(){
  const settings=await runtime.api.getSettings()
  const models=await runtime.api.listModels()
  vi.spyOn(runtime,"isTauriRuntime").mockReturnValue(true)
  const update=vi.fn()
  const view=render(<Diagnostics busy={false} go={vi.fn()} update={update} refresh={vi.fn()}
    stats={{}} settings={settings} models={models.map(m=>({...m,installed:false}))}/>)
  return {view,settings,models,update}
}
it("exports measurements without free text",()=>{
 const report=safeReport({provider:{ok:false,detail:"https://private/?token=secret"},screen:{ok:true,detail:"Private window",ms:5}},{action:{last:700,p95:900,n:5}})
 expect(report).not.toMatch(/private|token|secret/i)
 expect(report).toContain("action p95 900 ms")
})
it("stops microphone capture on leaving diagnostics",async()=>{
 const {view}=await setup()
 const off=vi.fn()
 vi.spyOn(runtime,"listenEvent").mockResolvedValue(off)
 const start=vi.spyOn(runtime.api,"startMicTest").mockResolvedValue(undefined)
 const stop=vi.spyOn(runtime.api,"stopMicTest").mockResolvedValue(undefined)
 fireEvent.click(screen.getByText("Test mic"))
 await waitFor(()=>expect(start).toHaveBeenCalled())
 await act(async()=>view.unmount())
 expect(stop).toHaveBeenCalledOnce()
 expect(off).toHaveBeenCalledOnce()
})
it("activates the recommended speech model only after installation",async()=>{
 const {models,update}=await setup()
 const m=models.find(m=>m.recommended)!
 vi.spyOn(runtime.api,"downloadModel").mockResolvedValue({...m,installed:true,runtimeReady:true})
 const save=vi.spyOn(runtime.api,"updateSettings").mockImplementation(async s=>s)
 fireEvent.click(screen.getByText(/Install ·/))
 await waitFor(()=>expect(update).toHaveBeenCalledOnce())
 expect(save.mock.calls[0][0].activeModelId).toBe(m.id)
})
it.each([true,false])("OpenCode quick setup respects connection test success=%s",async ok=>{
 vi.spyOn(runtime,"isTauriRuntime").mockReturnValue(true)
 vi.spyOn(runtime.api,"installedAgents").mockResolvedValue(["opencode"])
 vi.spyOn(runtime.api,"openCodeModels").mockResolvedValue(["opencode/test-free"])
 const check=vi.spyOn(runtime.api,"agentTestProvider")
 if(ok)check.mockResolvedValue("READY")
 else check.mockRejectedValue(new Error("Unavailable"))
 const apply=vi.fn().mockResolvedValue(undefined)
 render(<Providers current={{modelSpec:"demo:scripted",apiKey:"",baseUrl:""}} busy={false} apply={apply} done={()=>{}} onboarding/>)
 fireEvent.click(await screen.findByText("Set up OpenCode Free"))
 if(ok)await waitFor(()=>expect(apply).toHaveBeenCalledWith({modelSpec:"opencode:opencode/test-free",apiKey:"",baseUrl:""}))
 else {await screen.findByText(/Unavailable/);expect(apply).not.toHaveBeenCalled()}
})

it("never attaches a previous result without permission",async()=>{
 const {App}=await import("../App")
 vi.spyOn(runtime.api,"agentListRuns").mockResolvedValue([{id:"old",task:"Old request",summary:"Private old response",mode:"dry_run",status:"completed",durationMs:50,stepsCount:1,modelSpec:"demo:scripted",createdAt:"2026-12-16",appExe:"test"}])
 const start=vi.spyOn(runtime.api,"agentStartRun").mockResolvedValue("new")
 render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
 fireEvent.click(await screen.findByText("Run History"))
 fireEvent.click(await screen.findByText("Ask a follow-up →"))
 fireEvent.change(screen.getByLabelText("Task"),{target:{value:"New request"}})
 fireEvent.submit(screen.getByLabelText("Task").closest("form")!)
 await waitFor(()=>expect(start).toHaveBeenCalledOnce())
 expect(start.mock.calls[0][0].task).toBe("New request")
})
