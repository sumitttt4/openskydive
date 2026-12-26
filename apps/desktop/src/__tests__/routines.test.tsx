import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react"
import {afterEach,expect,it,vi} from "vitest"
import {Routines} from "../components/Routines"
import {App} from "../App"
import {api} from "../tauriApi"
afterEach(()=>{cleanup();localStorage.clear();vi.restoreAllMocks()})

it("adds a routine from one step per line and replaces the same phrase",async()=>{
  const save=vi.fn(async()=>{})
  render(<Routines routines={[{phrase:"good morning",steps:["Open Maps"]}]} save={save} run={()=>{}}/>)
  fireEvent.click(screen.getByText("Add routine"))
  fireEvent.click(screen.getByText("Save"))
  expect(screen.getByRole("alert").textContent).toContain("words")
  fireEvent.change(screen.getByLabelText("When I say"),{target:{value:"Good morning"}})
  fireEvent.change(screen.getByLabelText("Do this, one step per line"),{target:{value:"Open Mail\n\n Open Calendar "}})
  fireEvent.click(screen.getByText("Save"))
  await waitFor(()=>expect(save).toHaveBeenCalledWith([{phrase:"Good morning",steps:["Open Mail","Open Calendar"]}]))
})

it("runs a saved routine with one click",async()=>{
  const settings=await api.getSettings()
  vi.spyOn(api,"getSettings").mockResolvedValue({...settings,routines:[{phrase:"good morning",steps:["Open Mail"]}],
    agent:{...settings.agent,mode:"drive",modelSpec:"openai:gpt-4.1-mini"}})
  const run=vi.spyOn(api,"agentStartRun").mockResolvedValue("r")
  render(<App/>)
  fireEvent.click(await screen.findByText("Skip to Mission Control"))
  fireEvent.click(await screen.findByLabelText("Run good morning"))
  await waitFor(()=>expect(run).toHaveBeenCalledOnce())
  expect(run.mock.calls[0][0].task).toBe("good morning")
})
