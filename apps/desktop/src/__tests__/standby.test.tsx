import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react"
import {afterEach,expect,it,vi} from "vitest"
import {invoke} from "@tauri-apps/api/core"
import {Standby,wakeDraft} from "../components/Standby"
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}))
vi.mock("../tauriApi",()=>({isTauriRuntime:()=>true,listenEvent:async()=>()=>{}}))
afterEach(()=>{cleanup();vi.restoreAllMocks();vi.unstubAllGlobals();vi.mocked(invoke).mockReset()})

it("allows split wake words without accepting unrelated phrases",()=>{
  expect(wakeDraft("Hey, Sky Dive. Open Chrome")).toBe("Open Chrome")
  expect(wakeDraft("Hey Skydiver")).toBeNull()
  expect(wakeDraft("She said hey skydive")).toBeNull()
})
async function setup(){
  const stop=vi.fn(),draft=vi.fn()
  const track={stop,onended:null}
  const port={onmessage:null as null|((e:{data:{frame:Float32Array}})=>void)}
  vi.stubGlobal("AudioContext",class{
    resume=async()=>{}
    close=async()=>{}
    audioWorklet={addModule:async()=>{}}
    createMediaStreamSource=()=>({connect:(n:unknown)=>n})
  })
  vi.stubGlobal("AudioWorkletNode",class{port=port;connect(){}disconnect(){}})
  vi.stubGlobal("navigator",{mediaDevices:{getUserMedia:async()=>({getTracks:()=>[track],getAudioTracks:()=>[track]})}})
  render(<Standby available draft={draft}/>)
  fireEvent.click(screen.getByText("Hey Skydive · standby"))
  await screen.findByText(/Listening for/)
  function phrase(){
    act(()=>{for(let i=0;i<35;i++)port.onmessage?.({data:{frame:new Float32Array(320).fill(i<10?.08:0)}})})
  }
  return {phrase,stop,draft}
}
it("keeps a task spoken during wake transcription and produces only a draft",async()=>{
  const {phrase,draft,stop}=await setup()
  let wake!:(s:string)=>void
  vi.mocked(invoke).mockImplementationOnce(()=>new Promise<string>(resolve=>{wake=resolve})).mockResolvedValueOnce("Open Chrome")
  phrase();phrase()
  expect(invoke).toHaveBeenCalledOnce()
  await act(async()=>wake("Hey Skydive."))
  await waitFor(()=>expect(draft).toHaveBeenCalledWith("Open Chrome"))
  expect(stop).toHaveBeenCalledOnce()
  expect(vi.mocked(invoke).mock.calls.map(([name])=>name)).toEqual(["standby_transcribe","standby_transcribe"])
})
it("discards delayed audio after stop",async()=>{
  const {phrase,draft,stop}=await setup()
  vi.mocked(invoke).mockResolvedValue("Hey Skydive open Chrome")
  phrase()
  fireEvent.click(screen.getByText("Stop standby mic"))
  await act(async()=>{})
  expect(draft).not.toHaveBeenCalled()
  expect(stop).toHaveBeenCalledOnce()
})
