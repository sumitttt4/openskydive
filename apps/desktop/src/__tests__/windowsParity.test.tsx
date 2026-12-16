import {it,expect,vi} from "vitest"
import {renderHook,act} from "@testing-library/react"
import {classify} from "../live"
import {Latency,type Stats} from "../latency"
import {localVoice,useReplies} from "../replies"
import type {AgentStatusEvent} from "../types"

it("allows only exact home and end requests",()=>{
  for(const phrase of ["scroll to top","Go to the bottom!","go to top","scroll to the bottom"])expect(classify(phrase)).toBe("key")
  for(const phrase of ["go to top and send","do not scroll to top","scroll to top of bank account","end"])expect(classify(phrase)).toBe("conversation")
})
it("never sends speech to a network voice",()=>{
  const remote={localService:false,lang:"hi-IN"} as SpeechSynthesisVoice
  const local={localService:true,lang:"hi-IN"} as SpeechSynthesisVoice
  expect(localVoice([remote],"hi-IN")).toBeUndefined()
  expect(localVoice([remote,local],"hi")).toBe(local)
})
it("speaks once, cancels on recording and never replays stale Guide results",()=>{
  const synth={getVoices:()=>[{localService:true,lang:"en-US"}],speak:vi.fn(),cancel:vi.fn(),addEventListener:vi.fn(),removeEventListener:vi.fn()}
  vi.stubGlobal("speechSynthesis",synth)
  vi.stubGlobal("SpeechSynthesisUtterance",class {constructor(public text:string){}})
  const status={runId:"first",message:"Choose Search",phase:"completed"} as AgentStatusEvent
  const hook=renderHook(({id,busy})=>useReplies({...status,runId:id},busy),{initialProps:{id:"first",busy:false}})
  try{
    act(()=>hook.result.current.toggle(true))
    expect(synth.speak).not.toHaveBeenCalled()
    hook.rerender({id:"second",busy:false})
    expect(synth.speak).toHaveBeenCalledTimes(1)
    hook.rerender({id:"second",busy:true})
    expect(synth.cancel).toHaveBeenCalled()
    hook.rerender({id:"second",busy:false})
    expect(synth.speak).toHaveBeenCalledTimes(1)
  }finally{hook.unmount();localStorage.removeItem("os.localReplies");vi.unstubAllGlobals()}
})
it("counts skipped and failed requests separately from real input timings",()=>{
  let s:Stats={}
  const l=new Latency(next=>s=next)
  l.finished("early");l.submitted("early",1)
  l.submitted("unfinished",2)
  l.count("skipped");l.count("failed")
  l.submitted("ok",10)
  l.action({runId:"ok",input:8,capture:12,response:30,elapsed:60},70)
  l.finished("ok");l.end()
  expect(s.counts).toEqual({failed:1,skipped:1,withoutInput:2})
  expect(s.dispatch?.last).toBe(8)
  expect(s.action?.n).toBe(1)
})

import {route} from "../companion"
import {StreamSpeech} from "../streamSpeech"
it("preserves the wake word and local navigation in natural mode",()=>{
  expect(route("Go to the top",{wake:true})).toBe("")
  expect(classify(route("Hey Skydive, go to the top!",{wake:true,natural:true}))).toBe("key")
  expect(classify(route("go to the bottom and send",{natural:true}))).toBe("task")
})
it("reports interim speech for interruption without submitting a partial action",()=>{
  const final=vi.fn(),interim=vi.fn()
  let socket:any
  vi.stubGlobal("WebSocket",class {
    static OPEN=1
    readyState=1
    constructor(){socket=this}
    send(){}
    close(){}
  })
  const mic=new StreamSpeech("vosk","",final,vi.fn(),vi.fn(),interim)
  try{
    mic.open()
    mic.push(new Float32Array(320),true)
    socket.onmessage({data:JSON.stringify({partial:"stop"})})
    expect(interim).toHaveBeenCalledWith("stop")
    expect(final).not.toHaveBeenCalled()
    mic.close()
    socket.onmessage({data:JSON.stringify({text:"task send"})})
    expect(final).not.toHaveBeenCalled()
  }finally{mic.close();vi.unstubAllGlobals()}
})
