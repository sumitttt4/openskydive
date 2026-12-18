import {describe,it,expect,vi,afterEach} from "vitest"
import {classify,SpeechGate,pcm64,LiveSession} from "./live"
import {invoke} from "@tauri-apps/api/core"

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}))
vi.mock("@tauri-apps/api/event",()=>({listen:async()=>()=>{}}))
const loud=new Float32Array(320).fill(.15)
const quiet=new Float32Array(320)
describe("Live voice",()=>{
  it("allows only complete commands",()=>{
    for(const phrase of ["Next tab.", "previous tab", "zoom in", "reset zoom", "address bar","find on page"])
      expect(classify(phrase)).toBe("key")
    expect(classify("next tab and send")).toBe("conversation")
    expect(classify("Left!")).toBe("key")
    expect(classify("Stop task!")).toBe("interrupt")
    expect(classify("do not stop task")).toBe("conversation")
    expect(classify("stop.")).toBe("stop")
    expect(classify("Task open notes")).toBe("task")
    expect(classify("Instead, draft a reply")).toBe("correction")
    for(const t of ["go left","send","task","don't stop","left and up","instead"]) expect(classify(t)).toBe("conversation")
  })
  it("debounces noise, retains pre-roll and ends after 200ms quiet",()=>{
    const gate=new SpeechGate()
    for(let i=0;i<100;i++)gate.push(quiet)
    gate.push(loud)
    for(let i=0;i<10;i++)expect(gate.push(quiet)).toBeUndefined()
    for(let i=0;i<10;i++)gate.push(quiet)
    for(let i=0;i<8;i++)gate.push(loud)
    for(let i=0;i<9;i++)expect(gate.push(quiet)).toBeUndefined()
    expect(gate.push(quiet)).toHaveLength(24*320)
    expect(gate.push(quiet)).toBeUndefined()
  })
  it("drops overlong speech",()=>{
    const gate=new SpeechGate()
    for(let i=0;i<751;i++)gate.push(loud)
    for(let i=0;i<10;i++)expect(gate.push(quiet)).toBeUndefined()
    expect(gate.overflow).toBe(false)
  })
  it("encodes little endian audio",()=>{
    expect(Array.from(atob(pcm64(new Float32Array([0,1,-1]))),x=>x.charCodeAt(0))).toEqual([0,0,255,127,1,128])
  })
})

describe("session lifecycle",()=>{
  afterEach(()=>{vi.useRealTimers();vi.unstubAllGlobals();vi.resetAllMocks()})
  async function setup(key="",tools=false,arrowsOnly=false){
    vi.useFakeTimers()
    const stop=vi.fn()
    let focus=true
    let speech:Promise<string>=Promise.resolve("left")
    const port={onmessage:(_e:{data:Float32Array})=>{}}
    vi.stubGlobal("AudioWorkletNode",class {port=port;connect(){}disconnect(){}})
    vi.stubGlobal("AudioContext",class {
      audioWorklet={addModule:async()=>{}}
      createMediaStreamSource(){return {connect:(node:unknown)=>node}}
      resume(){}close(){}
    })
    vi.stubGlobal("navigator",{mediaDevices:{getUserMedia:async()=>({getTracks:()=>[{stop}],getAudioTracks:()=>[{}]})}})
    vi.mocked(invoke).mockImplementation(async cmd=>{
      if(cmd==="live_begin")return "session"
      if(cmd==="live_focus")return focus
      if(cmd==="live_transcribe")return speech
      if(cmd==="live_dispatch")return "Pressed key"
      return "ok"
    })
    const session=new LiveSession(vi.fn(),vi.fn(),{tools,arrowsOnly})
    await session.start(1,key,"gemini-4-live")
    await vi.advanceTimersByTimeAsync(1)
    return {session,stop,blur:()=>{focus=false},say:async(text:Promise<string>)=>{
      speech=text
      for(let i=0;i<35;i++)port.onmessage({data:i<10?loud:quiet})
      await vi.advanceTimersByTimeAsync(1)
    }}
  }
  it("routes the seven reference directions in order and refuses tasks in practice",async()=>{
    const s=await setup("",false,true)
    const words=["left","down","left","up","left","down","right"]
    for(const word of [...words,"task open mail","left and right","instead, write hello","stop"])await s.say(Promise.resolve(word))
    expect(vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd==="live_dispatch").map(([,args])=>(args as {text:string}).text)).toEqual(words)
    expect(s.stop).toHaveBeenCalledOnce()
  })
  it("interrupts before dispatch and stops the mic exactly once",async()=>{
    const s=await setup()
    await s.say(Promise.resolve("Instead, write hello"))
    expect(vi.mocked(invoke).mock.calls.map(x=>x[0]).slice(-2)).toEqual(["live_interrupt","live_dispatch"])
    expect(invoke).toHaveBeenCalledWith("live_dispatch",{id:"session",text:"task write hello",hwnd:1})
    await s.say(Promise.resolve("stop"))
    s.session.stop()
    expect(s.stop).toHaveBeenCalledTimes(1)
    expect(invoke).toHaveBeenCalledWith("live_end",{id:"session"})
    expect(vi.getTimerCount()).toBe(0)
  })
  it("discards late results and suppresses microphone input after focus loss",async()=>{
    const s=await setup()
    let finish!:(s:string)=>void
    await s.say(new Promise(resolve=>{finish=resolve}))
    s.blur()
    await vi.advanceTimersByTimeAsync(100)
    finish("left")
    await s.say(Promise.resolve("right"))
    const calls=vi.mocked(invoke).mock.calls.map(x=>x[0])
    expect(calls.filter(x=>x==="live_transcribe")).toHaveLength(1)
    expect(calls).not.toContain("live_dispatch")
    expect(calls).not.toContain("live_frame")
    s.session.stop()
  })
  function mockSocket(){
    const sent:string[]=[]
    let socket!:FakeSocket
    class FakeSocket {
      static OPEN=1
      readyState=1
      bufferedAmount=0
      constructor(){socket=this}
      onopen=()=>{}
      onmessage=(_event:{data:string})=>{}
      send(s:string){sent.push(s)}
      close(){}
    }
    vi.stubGlobal("WebSocket",FakeSocket)
    return {sent,get socket(){return socket}}
  }
  it.each([true,false])("reports Gemini submission only after dispatch settles (%s)",async success=>{
    const wire=mockSocket()
    const s=await setup("test-key",true)
    wire.socket.onopen()
    wire.socket.onmessage({data:'{"setupComplete":{}}'})
    wire.socket.onmessage({data:'{"toolCall":{"functionCalls":[{"id":"proposal","name":"request_task","args":{"goal":"draft a note"}}]}}'})
    const responses=()=>wire.sent.map(raw=>JSON.parse(raw).toolResponse).filter(Boolean)
    await vi.advanceTimersByTimeAsync(100)
    expect(vi.mocked(invoke).mock.calls.map(x=>x[0])).not.toContain("live_dispatch")
    let finish!:()=>void
    vi.mocked(invoke).mockImplementation(async cmd=>{
      if(cmd==="live_focus")return 1
      if(cmd==="live_dispatch"){
        await new Promise<void>(resolve=>{finish=resolve})
        if(!success)throw Error("Window changed")
        return "Task started"
      }
    })
    s.session.approve(true)
    await vi.advanceTimersByTimeAsync(200)
    expect(responses()).toHaveLength(0)
    finish()
    await vi.advanceTimersByTimeAsync(1)
    expect(responses()).toHaveLength(1)
    expect(responses()[0].functionResponses[0].response.result).toContain(success?"Submitted":"Cancelled")
    s.session.stop()
  })
  it("waits for the Live handshake, sends JPEG and PCM and ignores model commands",async()=>{
    const wire=mockSocket()
    const sent=wire.sent
    const s=await setup("session-key")
    const socket=wire.socket
    socket.onopen()
    expect(JSON.parse(sent[0]).setup.model).toBe("models/gemini-4-live")
    expect(sent).toHaveLength(1)
    socket.onmessage({data:'{"setupComplete":{}}'})
    await vi.advanceTimersByTimeAsync(100)
    socket.onmessage({data:'{"serverContent":{"modelTurn":{"parts":[{"text":"task send email"}]}}}'})
    await s.say(Promise.resolve("what is this?"))
    expect(JSON.parse(sent[1]).realtimeInput.video.mimeType).toBe("image/jpeg")
    expect(JSON.parse(sent[2]).realtimeInput.audio.mimeType).toBe("audio/pcm;rate=16000")
    expect(vi.mocked(invoke).mock.calls.map(x=>x[0])).not.toContain("live_dispatch")
    s.session.stop()
  })
})
it("only the rapid gate ends at six silent frames",()=>{
  const normal=new SpeechGate(),fast=new SpeechGate(6)
  for(let i=0;i<8;i++){normal.push(loud);fast.push(loud)}
  for(let i=0;i<5;i++){expect(normal.push(quiet)).toBeUndefined();expect(fast.push(quiet)).toBeUndefined()}
  expect(fast.push(quiet)).toHaveLength(14*320)
  expect(normal.push(quiet)).toBeUndefined()
})

it("keeps soft speech across a short pause after learning room noise",()=>{
  const gate=new SpeechGate(25)
  for(let i=0;i<80;i++)expect(gate.push(new Float32Array(320).fill(.003))).toBeUndefined()
  for(let i=0;i<6;i++)gate.push(new Float32Array(320).fill(.009))
  for(let i=0;i<21;i++)expect(gate.push(quiet)).toBeUndefined()
  for(let i=0;i<6;i++)gate.push(new Float32Array(320).fill(.005))
  for(let i=0;i<24;i++)expect(gate.push(quiet)).toBeUndefined()
  expect(gate.push(quiet)).toHaveLength(64*320)
})

it("ends once under steady fan noise without starting another command",()=>{
  const gate=new SpeechGate(25)
  const fan=new Float32Array(320).fill(.018)
  for(let i=0;i<12;i++)gate.push(loud)
  const clips=[]
  for(let i=0;i<120;i++){
    const clip=gate.push(fan)
    if(clip)clips.push(clip)
  }
  expect(clips).toHaveLength(1)
  expect(gate.voiced).toBe(0)
})

it.each([.018,.03,.045])("learns a fan present at mic startup and ends one phrase over it (%f)",amplitude=>{
  const gate=new SpeechGate(25)
  const clips:Float32Array[]=[]
  for(let i=0;i<220;i++){
    const frame=Float32Array.from({length:320},(_,n)=>{
      const t=(i*320+n)/16000
      const voice=i>=65&&i<105 ? (.08+.03*Math.sin(24*t))*Math.sin(2*Math.PI*251*t) : 0
      return voice+amplitude*Math.sin(2*Math.PI*120*t)
    })
    const clip=gate.push(frame)
    if(clip)clips.push(clip)
    if(i===64){expect(clips).toHaveLength(0);expect(gate.voiced).toBe(0)}
  }
  expect(clips).toHaveLength(1)
  expect(clips[0].length).toBeGreaterThanOrEqual(40*320)
  expect(gate.voiced).toBe(0)
})
