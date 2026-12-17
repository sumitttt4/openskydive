import {it,expect,vi,afterEach} from "vitest"
import {render,screen,fireEvent,cleanup,waitFor} from "@testing-library/react"
import {AssistantPanel,ReminderBar} from "../components/Assistant"
import {useBook} from "../assistant"
import {invoke} from "@tauri-apps/api/core"
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}))
afterEach(()=>{cleanup();vi.clearAllMocks()})
const load=vi.fn()
function Demo({model="codex:codex"}){
 const a=useBook()
 return <><ReminderBar a={a}/><AssistantPanel a={a} draft="hello" model={model} scope={model} load={load}/></>
}
it("isolates preferences by model and requires deliberate draft inclusion",()=>{
 const view=render(<Demo/>)
 const field=screen.getByPlaceholderText("I prefer short replies")
 fireEvent.change(field,{target:{value:"plain language"}})
 expect(load).not.toHaveBeenCalled()
 view.rerender(<Demo model="acp:cursor"/>)
 expect((field as HTMLTextAreaElement).value).toBe("")
 view.rerender(<Demo/>)
 fireEvent.click(screen.getByText("Add to draft"))
 expect(load).toHaveBeenCalledWith(expect.stringContaining("plain language"))
 fireEvent.click(screen.getByText("Forget this model"))
 expect((field as HTMLTextAreaElement).value).toBe("")
})
it("adds and removes a local reminder without invoking a planner",()=>{
 render(<Demo/>)
 fireEvent.change(screen.getByLabelText("Reminder text"),{target:{value:"remind me in five minutes to stretch"}})
 fireEvent.click(screen.getByText("Set reminder"))
 expect(screen.getByText(/stretch ·/)).toBeTruthy()
 fireEvent.click(screen.getByText("Remove"))
 expect(screen.queryByText(/stretch ·/)).toBeNull()
 expect(invoke).not.toHaveBeenCalled()
})
it("sends only a planning request and does not run the result",async()=>{
 vi.mocked(invoke).mockResolvedValueOnce(["Check the title"])
 render(<Demo/>)
 fireEvent.change(screen.getByLabelText("Planning goal"),{target:{value:"Check document"}})
 fireEvent.click(screen.getByText("Plan with codex:codex"))
 await waitFor(()=>expect(screen.getByText("1. Check the title")).toBeTruthy())
 expect(invoke).toHaveBeenCalledTimes(1)
 expect(invoke).toHaveBeenCalledWith("parallel_plan",{model:"codex:codex",goal:"Check document",id:expect.any(String)})
 expect(load).not.toHaveBeenCalled()
})
