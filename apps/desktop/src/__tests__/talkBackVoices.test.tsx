import {render,screen,fireEvent,waitFor,cleanup} from "@testing-library/react"
import {it,expect,afterEach} from "vitest"
import {TalkBackVoices} from "../components/TalkBackVoices"

afterEach(()=>{cleanup();localStorage.clear()})

it("downloads a natural voice, uses it for replies, and can go back to the Windows voice",async()=>{
  render(<TalkBackVoices/>)
  expect(await screen.findByText(/Priyamvada/)).toBeTruthy()
  expect(screen.getByRole("radio",{checked:true}).textContent).toMatch(/In use/)
  fireEvent.click(screen.getAllByRole("button",{name:"Download"})[0])
  await waitFor(()=>expect(localStorage.getItem("os.replyVoice")).toBe("voice-en-us-amy"))
  expect(screen.getByRole("button",{name:"Hear Amy"})).toBeTruthy()
  fireEvent.click(screen.getAllByRole("radio")[0])
  expect(localStorage.getItem("os.replyVoice")).toBeNull()
  fireEvent.click(screen.getByRole("button",{name:"Delete Amy"}))
  await waitFor(()=>expect(screen.queryByRole("button",{name:"Hear Amy"})).toBeNull())
})
