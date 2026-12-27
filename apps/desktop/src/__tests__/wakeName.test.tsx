import {afterEach,expect,it,vi} from "vitest"
import {cleanup,fireEvent,render,screen} from "@testing-library/react"
import {afterWake,setWakeName,wakeName} from "../wakeName"
import {WakeName} from "../components/WakeName"
import {route} from "../companion"

afterEach(()=>{cleanup();localStorage.clear()})

it("answers to a chosen name, even when speech spells it differently",()=>{
  for(const said of ["Hey Jarvis, open Chrome","hey, jarvas open Chrome","Hey Jar vis. Open Chrome"])
    expect(afterWake(said,"Jarvis")?.toLowerCase()).toBe("open chrome")
  expect(afterWake("Hey Jarvis","Jarvis")).toBe("")
  expect(afterWake("Hey José abre Chrome","Jose")).toBe("abre Chrome")
  expect(afterWake("Hey Skydive, open Chrome","Jarvis")).toBe("open Chrome")
})
it("ignores other names, and near misses of short ones",()=>{
  for(const said of ["Hey James, open Chrome","I said hey Jarvis","Jarvis open Chrome","Hey"])expect(afterWake(said,"Jarvis")).toBeNull()
  expect(afterWake("Hey Mix open Chrome","Max")).toBeNull()
  expect(afterWake("Hey Jarvis","Skydive")).toBeNull()
})
it("uses the chosen name in Live too",()=>{
  setWakeName("Jarvis")
  expect(route("Hey Jarvis, draft a reply",{wake:true})).toBe("task draft a reply")
  expect(route("draft a reply",{wake:true})).toBe("")
})
it("saves a good name, explains a bad one, and goes back to Skydive when emptied",()=>{
  const changed=vi.fn()
  render(<WakeName onChange={changed}/>)
  const box=screen.getByLabelText("Name to call")
  const type=(value:string)=>{fireEvent.change(box,{target:{value}});fireEvent.blur(box)}
  type("Al");expect(screen.getByRole("alert").textContent).toMatch(/three letters/);expect(wakeName()).toBe("Skydive")
  type(" Jarvis ");expect(changed).toHaveBeenLastCalledWith("Jarvis");expect(wakeName()).toBe("Jarvis")
  type("");expect(wakeName()).toBe("Skydive")
})
