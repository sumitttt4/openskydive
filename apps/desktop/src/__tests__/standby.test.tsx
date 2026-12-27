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
async function setup(keepOn=false){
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
  const view=render(<Standby available keepOn={keepOn} draft={draft}/>)
  if(!keepOn)fireEvent.click(screen.getByText("Hey Skydive · standby"))
  await screen.findByText(/Listening for/,{},{timeout:2500})
  function phrase(loud=10){
    act(()=>{for(let i=0;i<loud+25;i++)port.onmessage?.({data:{frame:new Float32Array(320).fill(i<loud?.08:0)}})})
  }
  return {phrase,stop,draft,view}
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

it("releases the mic on a stalled recognizer and ignores its late result",async()=>{
  const {phrase,draft,stop}=await setup()
  vi.useFakeTimers()
  try{
    let finish!:(s:string)=>void
    vi.mocked(invoke).mockImplementationOnce(()=>new Promise<string>(resolve=>{finish=resolve}))
    phrase()
    await act(async()=>vi.advanceTimersByTimeAsync(30001))
    expect(stop).toHaveBeenCalledOnce()
    expect(screen.getByText(/speech timed out/)).toBeTruthy()
    await act(async()=>finish("Hey Skydive, open Chrome"))
    expect(draft).not.toHaveBeenCalled()
  }finally{vi.useRealTimers()}
})

it("does not treat later background speech as a task after an empty follow-up",async()=>{
  const {phrase,draft}=await setup()
  vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive").mockResolvedValueOnce("").mockResolvedValueOnce("Open mail")
  for(let i=0;i<3;i++){phrase();await act(async()=>{})}
  expect(draft).not.toHaveBeenCalled()
  expect(screen.getByText(/Speech heard/)).toBeTruthy()
})

it("kept on, starts by itself, listens again after a task and stays off once stopped",async()=>{
  const {phrase,draft,stop}=await setup(true)
  vi.mocked(invoke).mockResolvedValue("Hey Skydive open Chrome")
  phrase()
  await waitFor(()=>expect(draft).toHaveBeenCalledWith("open Chrome"))
  expect(stop).toHaveBeenCalledOnce()
  await screen.findByText(/Listening for/,{},{timeout:2500})
  fireEvent.click(screen.getByText("Stop standby mic"))
  await new Promise(r=>setTimeout(r,1200))
  expect(screen.queryByText("Stop standby mic")).toBeNull()
})

it("checks only the start of long background talk, and all of a long command",async()=>{
  const {phrase,draft}=await setup()
  vi.mocked(invoke).mockClear()
  vi.mocked(invoke).mockResolvedValueOnce("people talking")
  phrase(200);await act(async()=>{})
  expect(vi.mocked(invoke).mock.calls.filter(c=>c[0]==="standby_transcribe")).toHaveLength(1)
  vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive open").mockResolvedValueOnce("Hey Skydive open Chrome and search for shoes")
  phrase(200);await act(async()=>{})
  await waitFor(()=>expect(draft).toHaveBeenCalledWith("open Chrome and search for shoes"))
  const sizes=vi.mocked(invoke).mock.calls.filter(c=>c[0]==="standby_transcribe").map(c=>(c[1] as {pcm:string}).pcm.length)
  expect(sizes).toHaveLength(3)
  expect(sizes[2]).toBeGreaterThan(sizes[1])
})

it("after a task, takes the next one without the name, and goes back to the name after thanks",async()=>{
  const {phrase,draft,view}=await setup(true)
  vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive open Chrome")
  phrase()
  await waitFor(()=>expect(draft).toHaveBeenCalledWith("open Chrome"))
  // The task runs, then ends.
  view.rerender(<Standby available={false} keepOn draft={draft}/>)
  view.rerender(<Standby available keepOn followUp="run-1" draft={draft}/>)
  await screen.findByText(/What next/,{},{timeout:2500})
  vi.mocked(invoke).mockResolvedValueOnce("Now open Gmail")
  phrase()
  await waitFor(()=>expect(draft).toHaveBeenCalledWith("Now open Gmail"))
  view.rerender(<Standby available={false} keepOn followUp="run-1" draft={draft}/>)
  view.rerender(<Standby available keepOn followUp="run-2" draft={draft}/>)
  await screen.findByText(/What next/,{},{timeout:2500})
  vi.mocked(invoke).mockResolvedValueOnce("Thank you.").mockResolvedValueOnce("Open mail")
  phrase();await act(async()=>{})
  phrase();await act(async()=>{})
  expect(draft).toHaveBeenCalledTimes(2)
  expect(screen.getByText(/Listening for/)).toBeTruthy()
},10000)

it("kept on, listens again after speech to text fails once",async()=>{
  const {phrase,draft}=await setup(true)
  vi.mocked(invoke).mockRejectedValueOnce(new Error("busy")).mockResolvedValueOnce("Hey Skydive open Chrome")
  phrase();await act(async()=>{})
  await screen.findByText(/Listening for/,{},{timeout:2500})
  phrase()
  await waitFor(()=>expect(draft).toHaveBeenCalledWith("open Chrome"))
})
