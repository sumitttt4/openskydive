import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react"
import {afterEach,expect,it,vi} from "vitest"
import {invoke} from "@tauri-apps/api/core"
import {Standby,wakeDraft} from "../components/Standby"
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}))
const events=vi.hoisted(()=>new Map<string,()=>void>())
vi.mock("../tauriApi",()=>({isTauriRuntime:()=>true,listenEvent:async(key:string,handler:()=>void)=>{
  events.set(key,handler)
  return ()=>{if(events.get(key)===handler)events.delete(key)}
}}))
afterEach(()=>{cleanup();vi.restoreAllMocks();vi.unstubAllGlobals();vi.mocked(invoke).mockReset()})

it("allows split wake words without accepting unrelated phrases",()=>{
  expect(wakeDraft("Hey, Sky Dive. Open Chrome")).toBe("Open Chrome")
  expect(wakeDraft("Hey Skydiver")).toBeNull()
  expect(wakeDraft("She said hey skydive")).toBeNull()
})
async function setup(keepOn=false,fakeTime=false){
  const stop=vi.fn(),draft=vi.fn()
  const track={stop,onended:null,muted:false}
  const port={onmessage:null as null|((e:{data:{frame:Float32Array}})=>void)}
  vi.stubGlobal("AudioContext",class{
    resume=async()=>{}
    close=async()=>{}
    audioWorklet={addModule:async()=>{}}
    createMediaStreamSource=()=>({connect:(n:unknown)=>n})
  })
  vi.stubGlobal("AudioWorkletNode",class{port=port;connect(){}disconnect(){}})
  vi.stubGlobal("navigator",{mediaDevices:{getUserMedia:async()=>({getTracks:()=>[track],getAudioTracks:()=>[track]})}})
  if(fakeTime)vi.useFakeTimers()
  const view=render(<Standby available keepOn={keepOn} draft={draft}/>)
  if(!keepOn)fireEvent.click(screen.getByText("Hey Skydive · standby"))
  if(fakeTime)await act(async()=>vi.advanceTimersByTimeAsync(1))
  else await screen.findByText(/Listening for/,{},{timeout:2500})
  function phrase(loud=10){
    act(()=>{for(let i=0;i<loud+25;i++)port.onmessage?.({data:{frame:new Float32Array(320).fill(i<loud?.08:0)}})})
  }
  return {phrase,stop,draft,view,port,track}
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
  expect(stop).not.toHaveBeenCalled()
  await screen.findByText(/Listening for/,{},{timeout:2500})
  fireEvent.click(screen.getByText("Stop standby mic"))
  expect(stop).toHaveBeenCalledOnce()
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

it("requires the chosen wake name again after finishing, even in another app",async()=>{
  const {phrase,draft,view,stop}=await setup(true)
  localStorage.setItem("os.wakeName","Jarvis")
  try{
    view.rerender(<Standby available keepOn activeRun="one" draft={draft}/>)
    act(()=>window.dispatchEvent(new Event("blur")))
    view.rerender(<Standby available keepOn draft={draft}/>)
    vi.mocked(invoke).mockResolvedValueOnce("Open mail").mockResolvedValueOnce("Hey Jarvis, open mail")
    phrase();await act(async()=>{})
    expect(draft).not.toHaveBeenCalled()
    phrase();await act(async()=>{})
    expect(draft).toHaveBeenCalledExactlyOnceWith("open mail")
    expect(stop).not.toHaveBeenCalled()
  }finally{localStorage.removeItem("os.wakeName")}
})

it("kept on, listens again after speech to text fails once",async()=>{
  const {phrase,draft}=await setup(true)
  vi.mocked(invoke).mockRejectedValueOnce(new Error("busy")).mockResolvedValueOnce("Hey Skydive open Chrome")
  phrase();await act(async()=>{})
  await screen.findByText(/Listening for/,{},{timeout:2500})
  phrase()
  await waitFor(()=>expect(draft).toHaveBeenCalledWith("open Chrome"))
})

it("keeps a quiet mic open and stops when audio frames actually stall",async()=>{
  const {port,stop}=await setup(false,true)
  try{
    for(let i=0;i<14;i++){
      port.onmessage?.({data:{frame:new Float32Array(320)}})
      await act(async()=>vi.advanceTimersByTimeAsync(1000))
    }
    expect(stop).not.toHaveBeenCalled()
    expect(screen.getByText(/Listening for/)).toBeTruthy()
    expect(invoke).not.toHaveBeenCalled()
    await act(async()=>vi.advanceTimersByTimeAsync(6000))
    expect(stop).toHaveBeenCalledOnce()
    expect(screen.getByText(/Audio stopped/)).toBeTruthy()
  }finally{vi.useRealTimers()}
})

it("does not reopen standby after stop during the startup delay",async()=>{
  vi.useFakeTimers()
  try{
    const create=vi.fn()
    vi.stubGlobal("AudioContext",class {constructor(){create()}})
    render(<Standby available keepOn draft={vi.fn()}/>)
    act(()=>window.dispatchEvent(new Event("pagehide")))
    await act(async()=>vi.advanceTimersByTimeAsync(1500))
    expect(create).not.toHaveBeenCalled()
  }finally{vi.useRealTimers()}
})

it("recognizes after 440 ms of silence and preserves the start of a phrase",async()=>{
  const {port,draft}=await setup()
  vi.mocked(invoke).mockResolvedValue("Hey Skydive open Chrome")
  const push=(volume:number)=>port.onmessage?.({data:{frame:new Float32Array(320).fill(volume)}})
  act(()=>{
    for(let i=0;i<12;i++)push(.08)
    for(let i=0;i<21;i++)push(0)
  })
  expect(invoke).not.toHaveBeenCalled()
  await act(async()=>push(0))
  expect(draft).toHaveBeenCalledWith("open Chrome")
  expect(invoke).toHaveBeenCalledOnce()
})

it("can open an app while the user is still talking, then submits the complete command once",async()=>{
  const {port,view,draft,stop}=await setup(true)
  const partial=vi.fn()
  view.rerender(<Standby available keepOn drive draft={draft} onPartial={partial}/>)
  const audio=async(count:number,value:number)=>act(async()=>{
    for(let i=0;i<count;i++)port.onmessage?.({data:{frame:new Float32Array(320).fill(value)}})
  })
  vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive, open Chrome and")
    .mockResolvedValueOnce(true).mockResolvedValueOnce("Hey Skydive, open Chrome and search")
    .mockResolvedValueOnce("Hey Skydive, open Chrome and search for shoes")
  await audio(34,.08)
  expect(invoke).not.toHaveBeenCalled()
  await audio(1,.08)
  expect(partial).toHaveBeenCalledWith("open Chrome and")
  expect(invoke).toHaveBeenCalledWith("standby_open",{text:"open Chrome and"})
  await audio(30,.08)
  expect(draft).not.toHaveBeenCalled()
  await audio(22,0)
  expect(draft).toHaveBeenCalledOnce()
  expect(draft).toHaveBeenCalledWith("open Chrome and search for shoes")
  expect(vi.mocked(invoke).mock.calls.filter(([name])=>name==="standby_open")).toHaveLength(1)
  expect(stop).not.toHaveBeenCalled()
})

it("accepts only addressed corrections during a run and ignores its own reply without releasing the mic",async()=>{
  const {view,phrase,draft,stop}=await setup(true)
  view.rerender(<Standby available keepOn activeRun="one" draft={draft}/>)
  vi.mocked(invoke).mockResolvedValueOnce("instead make it red")
    .mockResolvedValueOnce("Hey Skydive, instead make it blue").mockResolvedValueOnce(true)
    .mockResolvedValueOnce("Hey Skydive, stop task").mockResolvedValueOnce(true)
  for(let i=0;i<3;i++){phrase();await act(async()=>{})}
  expect(invoke).toHaveBeenCalledWith("standby_change",{runId:"one",text:"instead make it blue"})
  expect(invoke).toHaveBeenCalledWith("standby_change",{runId:"one",text:"stop task"})
  expect(invoke).toHaveBeenCalledTimes(5)
  expect(draft).not.toHaveBeenCalled()
  view.rerender(<Standby available keepOn draft={draft}/>)
  view.rerender(<Standby available keepOn muted="Reading reply" draft={draft}/>)
  phrase(55);await act(async()=>{})
  expect(invoke).toHaveBeenCalledTimes(5)
  view.rerender(<Standby available keepOn draft={draft}/>)
  vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive, Open Calendar")
  phrase();await act(async()=>{})
  expect(draft).toHaveBeenCalledWith("Open Calendar")
  expect(stop).not.toHaveBeenCalled()
})

it("discards a delayed change when the run ends and a late preview after Stop",async()=>{
  const {port,phrase,view,draft}=await setup(true)
  let finish!:(text:string)=>void
  vi.mocked(invoke).mockImplementation(()=>new Promise<string>(resolve=>{finish=resolve}))
  view.rerender(<Standby available keepOn activeRun="one" drive draft={draft}/>)
  phrase()
  view.rerender(<Standby available keepOn drive draft={draft}/>)
  await act(async()=>finish("Hey Skydive, instead open Chrome"))
  act(()=>{for(let i=0;i<40;i++)port.onmessage?.({data:{frame:new Float32Array(320).fill(.08)}})})
  fireEvent.click(screen.getByText("Stop standby mic"))
  await act(async()=>finish("Hey Skydive, open Chrome and search"))
  expect(vi.mocked(invoke).mock.calls.map(([key])=>key)).toEqual(["standby_transcribe","standby_transcribe"])
  expect(draft).not.toHaveBeenCalled()
})

it("keeps the wake mic through a tray hide until tray Stop, which also disables auto-start",async()=>{
  const {phrase,view,draft,stop}=await setup(true)
  const halt=vi.fn()
  view.rerender(<Standby available keepOn draft={draft} onHalt={halt}/>)
  act(()=>events.get("standby://hidden")?.())
  expect(stop).not.toHaveBeenCalled()
  vi.mocked(invoke).mockResolvedValue("Hey Skydive, open Calendar")
  phrase();await act(async()=>{})
  expect(draft).toHaveBeenCalledWith("open Calendar")
  act(()=>events.get("standby://stop")?.())
  expect(stop).toHaveBeenCalledOnce()
  expect(halt).toHaveBeenCalledOnce()
  expect(screen.queryByText("Stop standby mic")).toBeNull()
})

it("closes a one-time draft mic when hiding to tray",async()=>{
  const {stop}=await setup()
  act(()=>events.get("standby://hidden")?.())
  expect(stop).toHaveBeenCalledOnce()
})

it("keeps listening after cancelling a command and only stops when addressed",async()=>{
  const {phrase,stop,draft}=await setup(true)
  vi.mocked(invoke).mockResolvedValueOnce("stop listening").mockResolvedValueOnce("Hey Skydive cancel")
    .mockResolvedValueOnce("Hey Skydive stop listening")
  for(let i=0;i<2;i++){phrase();await act(async()=>{})}
  expect(stop).not.toHaveBeenCalled()
  phrase();await act(async()=>{})
  expect(stop).toHaveBeenCalledOnce()
  expect(draft).not.toHaveBeenCalled()
})

it("accepts only an addressed stop during playback, never echoes or partial launches",async()=>{
  const {phrase,view,draft,stop}=await setup(true)
  const interrupt=vi.fn()
  view.rerender(<Standby available keepOn drive draft={draft} reading interrupt={interrupt}/>)
  for(const text of ["Stop","Hey Skydive, open Chrome and post it","हे स्काईडाइव, बोलना बंद करो।"]){
    vi.mocked(invoke).mockResolvedValueOnce(text)
    phrase(45)
    await act(async()=>{})
  }
  expect(interrupt).toHaveBeenCalledOnce()
  expect(stop).not.toHaveBeenCalled()
  expect(draft).not.toHaveBeenCalled()
  expect(vi.mocked(invoke).mock.calls.every(([cmd])=>cmd==="standby_transcribe")).toBe(true)
})

it("overlaps decoding with a pause but discards the tentative result on more speech",async()=>{
  const {port,draft}=await setup(true)
  const frames=async(n:number,level:number)=>act(async()=>{
    for(let i=0;i<n;i++)port.onmessage?.({data:{frame:new Float32Array(320).fill(level)}})
  })
  vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive open Chrome").mockResolvedValueOnce("Hey Skydive open Chrome instead open Notepad")
  await frames(10,.08);await frames(20,0)
  expect(invoke).toHaveBeenCalledOnce()
  expect(draft).not.toHaveBeenCalled()
  await frames(8,.08);await frames(22,0)
  expect(draft).toHaveBeenCalledExactlyOnceWith("open Chrome instead open Notepad")
})

it("queues an addressed task during an active run without changing the run",async()=>{
  const {phrase,view,draft}=await setup(true)
  const enqueue=vi.fn(()=>true)
  view.rerender(<Standby available keepOn activeRun="a" draft={draft} enqueue={enqueue}/>)
  vi.mocked(invoke).mockResolvedValueOnce("Queue open mail").mockResolvedValueOnce("Hey Skydive queue open Notepad")
  for(let i=0;i<2;i++){phrase();await act(async()=>{})}
  expect(enqueue).toHaveBeenCalledExactlyOnceWith("open Notepad")
  expect(draft).not.toHaveBeenCalled()
  expect(invoke).toHaveBeenCalledTimes(2)
})

it("processes eight simulated hours of worklet frames across tray and focus changes",async()=>{
  const commands=["open Notepad","next tab","क्रोम खोलो","Chrome kholo"]
  let frameCount=0
  const frame=()=>{frameCount++}
  const {port,draft,stop,view}=await setup(true,true)
  view.rerender(<Standby available keepOn draft={draft} onFrame={frame}/>)
  try{
    await act(async()=>vi.advanceTimersByTimeAsync(200))
    const silence={data:{frame:new Float32Array(320)}}
    const sound={data:{frame:new Float32Array(320).fill(.085)}}
    for(let minute=0;minute<480;minute++){
      const command=commands[minute%commands.length]
      vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive "+command)
      await act(async()=>{
        window.dispatchEvent(new Event(minute%2?"focus":"blur"))
        events.get("standby://hidden")?.()
        for(let second=0;second<60;second++){
          for(let frame=0;frame<50;frame++)port.onmessage?.(second===5&&frame<20?sound:silence)
          await vi.advanceTimersByTimeAsync(1000)
        }
      })
      expect(draft).toHaveBeenCalledTimes(minute+1)
      expect(draft).toHaveBeenLastCalledWith(command)
    }
    expect(frameCount).toBe(1_440_000)
    expect(invoke).toHaveBeenCalledTimes(480)
    expect(stop).not.toHaveBeenCalled()
    act(()=>events.get("standby://stop")?.())
    await act(async()=>vi.advanceTimersByTimeAsync(60000))
    expect(stop).toHaveBeenCalledOnce()
    expect(vi.getTimerCount()).toBe(0)
  }finally{vi.useRealTimers()}
},90000)

it("keeps the original foreground handle for local input and clears the meter",async()=>{
  const {view,phrase,draft}=await setup(true)
  const meter=vi.fn().mockResolvedValueOnce(41).mockResolvedValue(42)
  const timing=vi.fn()
  view.rerender(<Standby available keepOn draft={draft} onMeter={meter} onTiming={timing}/>)
  vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive next tab")
  phrase()
  await act(async()=>{})
  expect(meter).toHaveBeenLastCalledWith(null)
  expect(timing).toHaveBeenCalledWith(expect.any(Number),41)
  expect(draft).toHaveBeenCalledWith("next tab")
})

it("recovers from a muted track even when silent frames still arrive",async()=>{
  const {track,stop,port,phrase,draft}=await setup(true,true)
  try{
    await act(async()=>vi.advanceTimersByTimeAsync(200))
    track.muted=true
    for(let i=0;i<9;i++){
      await act(async()=>{
        port.onmessage?.({data:{frame:new Float32Array(320)}})
        await vi.advanceTimersByTimeAsync(1000)
      })
    }
    expect(stop).toHaveBeenCalledOnce()
    track.muted=false
    await act(async()=>vi.advanceTimersByTimeAsync(1100))
    vi.mocked(invoke).mockResolvedValueOnce("Hey Skydive open Paint")
    phrase();await act(async()=>{})
    expect(draft).toHaveBeenCalledWith("open Paint")
  }finally{vi.useRealTimers()}
})
