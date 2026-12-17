import {it,expect,vi,afterEach} from "vitest"
import {cleanup,fireEvent,render,screen} from "@testing-library/react"
import {route,prompt,shortTask} from "./companion"
import {Results,StreamSpeech} from "./streamSpeech"
import {LivePanel} from "./components/LivePanel"
import {portrait,skins} from "./components/Buddy"
afterEach(()=>{cleanup();localStorage.clear();vi.unstubAllGlobals()})
it("limits wake activation to a full phrase and keeps emergency stop available",()=>{
 expect(route("left",{wake:true})).toBe("")
 expect(route("Skydiver left",{wake:true})).toBe("")
 expect(route("Hey Skydive, left",{wake:true})).toBe("left")
 expect(route("stop",{wake:true})).toBe("stop")
 expect(route("Hey Skydive, draft a reply",{wake:true})).toBe("task draft a reply")
 expect(route("write a note",{natural:true})).toBe("task write a note")
 expect(route("what should I write?",{natural:true})).toBe("what should I write?")
})
it("routes only simple requests and opts out of memory by default",()=>{
 expect(shortTask("click file")).toBe(true)
 expect(shortTask("click File and then select Save")).toBe(false)
 expect(shortTask("draft an email")).toBe(false)
 expect(prompt("open docs")).toBe("open docs")
 expect(prompt("draft","be concise")).toContain("be concise")
})
it("separates streaming partials and merges finalized chunks",()=>{
 const r=new Results()
 const part=(transcript:string,is_final:boolean,speech_final=false)=>r.read({is_final,speech_final,channel:{alternatives:[{transcript}]}})
 expect(part("left",false)).toEqual({partial:"left"})
 expect(part("task open",true)).toEqual({})
 expect(part("notes",true,true)).toEqual({final:"task open notes"})
 expect(r.read({partial:"right"})).toEqual({partial:"right"})
 expect(r.read({text:"left"})).toEqual({final:"left"})
})
it("uses a single socket per focused window and discards late transcripts",()=>{
 const sockets:Socket[]=[]
 class Socket{
  static OPEN=1
  readyState=1
  bufferedAmount=0
  send=vi.fn()
  close=vi.fn()
  onopen=()=>{}
  onmessage=(_event:{data:string})=>{}
  constructor(){sockets.push(this)}
 }
 vi.stubGlobal("WebSocket",Socket)
 const receive=vi.fn()
 const stream=new StreamSpeech("vosk","",receive,vi.fn(),vi.fn())
 stream.open()
 const first=sockets[0]
 first.onopen()
 for(let i=0;i<8;i++)stream.push(new Float32Array(320),true)
 expect(first.send).toHaveBeenCalledTimes(9)
 first.onmessage({data:'{"partial":"up"}'})
 expect(receive).not.toHaveBeenCalled()
 first.onmessage({data:'{"text":"up"}'})
 expect(receive).toHaveBeenCalledTimes(1)
 stream.close()
 stream.open()
 first.onmessage({data:'{"text":"left"}'})
 expect(receive).toHaveBeenCalledTimes(1)
 stream.close()
})
it("offers six characters, persists selection and hides the character",()=>{
 render(<LivePanel speechReady setupSpeech={()=>{}} hwnd={1} windows={[]} busy={false} byok={false} current={{modelSpec:"ollama:test",apiKey:"",baseUrl:""}}/>)
 fireEvent.click(screen.getByText(/Companion ·/))
 for(const name of skins)fireEvent.click(screen.getByText(name))
 expect(JSON.parse(localStorage.getItem("live-look")!).skin).toBe(5)
 fireEvent.click(screen.getByText("Shuffle"))
 expect(JSON.parse(localStorage.getItem("live-look")!).skin).not.toBe(5)
 fireEvent.click(screen.getByText("Hide"))
 expect(JSON.parse(localStorage.getItem("live-look")!).skin).toBe(-1)
})
it("rejects SVG and oversized photos before decoding",async()=>{
 await expect(portrait(new File(["x"],"x.svg",{type:"image/svg+xml"}))).rejects.toThrow()
 await expect(portrait({type:"image/jpeg",size:9000000} as File)).rejects.toThrow()
})
it("keeps conversational corrections opt-in and respects the wake phrase",()=>{
  expect(route("Actually, make it shorter",{natural:true})).toBe("instead make it shorter")
  expect(route("Actually, make it shorter",{natural:true,wake:true})).toBe("")
  expect(route("Actually, make it shorter",{})).toBe("Actually, make it shorter")
  expect(route("Actually, send it",{natural:true})).toBe("Actually, send it")
})

it("requires a local speech model before opening the microphone in default mode",()=>{
 const setupSpeech=vi.fn()
 render(<LivePanel speechReady={false} setupSpeech={setupSpeech} hwnd={1} windows={[]} busy={false} byok={false} current={{modelSpec:"demo:scripted",apiKey:"",baseUrl:""}}/>)
 expect((screen.getByText("Start Live") as HTMLButtonElement).disabled).toBe(true)
 fireEvent.click(screen.getByText("Set up speech"))
 expect(setupSpeech).toHaveBeenCalledOnce()
})
