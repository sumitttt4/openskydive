import {renderHook,act} from "@testing-library/react"
import {it,expect,vi,afterEach} from "vitest"
import {useReplies} from "../replies"
import type {AgentStatusEvent} from "../types"

afterEach(()=>{vi.unstubAllGlobals(); localStorage.clear()})
it("speaks a fast voice result once after startup, respects mute and allows replay",()=>{
  const speak=vi.fn()
  vi.stubGlobal("speechSynthesis",{speak,cancel:vi.fn(),getVoices:()=>[{localService:true,lang:"en-US"}],addEventListener:vi.fn(),removeEventListener:vi.fn()})
  vi.stubGlobal("SpeechSynthesisUtterance",class {constructor(public text:string){}})
  const {result,rerender}=renderHook(({busy,id})=>useReplies({runId:id,phase:"completed",message:"Chrome opened"} as AgentStatusEvent,busy,true),{initialProps:{busy:true,id:"one"}})
  expect(speak).not.toHaveBeenCalled()
  rerender({busy:false,id:"one"})
  rerender({busy:false,id:"one"})
  expect(speak).toHaveBeenCalledOnce()
  expect(speak.mock.calls[0][0].text).toBe("Chrome opened")
  act(()=>result.current.toggle(false))
  rerender({busy:false,id:"two"})
  expect(speak).toHaveBeenCalledOnce()
  act(()=>result.current.play())
  expect(speak).toHaveBeenCalledTimes(2)
})

it("uses installed Windows speech if WebView has no local voice, and stops on Escape",async()=>{
  const invoke=vi.fn().mockResolvedValue(undefined)
  vi.stubGlobal("__TAURI_INTERNALS__",{invoke})
  vi.stubGlobal("speechSynthesis",undefined)
  const {unmount}=renderHook(()=>useReplies({runId:"local",phase:"completed",message:"Ready"} as AgentStatusEvent,false,true))
  expect(invoke.mock.calls[0]?.slice(0,2)).toEqual(["speak_local_reply",{text:"Ready",voice:null}])
  window.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}))
  expect(invoke.mock.calls[1]?.slice(0,2)).toEqual(["speak_local_reply",{text:""}])
  unmount()
})

it("reads with the natural voice chosen on the Voice page, even when WebView has voices",()=>{
  const invoke=vi.fn().mockResolvedValue(undefined)
  const speak=vi.fn()
  vi.stubGlobal("__TAURI_INTERNALS__",{invoke})
  vi.stubGlobal("speechSynthesis",{speak,cancel:vi.fn(),getVoices:()=>[{localService:true,lang:"en-US"}],addEventListener:vi.fn(),removeEventListener:vi.fn()})
  localStorage.setItem("os.replyVoice","voice-en-us-amy")
  const {unmount}=renderHook(()=>useReplies({runId:"amy",phase:"completed",message:"Posted"} as AgentStatusEvent,false,true))
  expect(speak).not.toHaveBeenCalled()
  expect(invoke.mock.calls[0]?.slice(0,2)).toEqual(["speak_local_reply",{text:"Posted",voice:"voice-en-us-amy"}])
  unmount()
})

it("unblocks listening when speech synthesis fails",()=>{
  const speak=vi.fn()
  vi.stubGlobal("speechSynthesis",{speak,cancel:vi.fn(),getVoices:()=>[{localService:true,lang:"en-US"}],addEventListener:vi.fn(),removeEventListener:vi.fn()})
  vi.stubGlobal("SpeechSynthesisUtterance",class {})
  const {result}=renderHook(()=>useReplies({runId:"error",phase:"completed",message:"Hello"} as AgentStatusEvent,false,true))
  expect(result.current.talking).toBe(true)
  act(()=>speak.mock.calls[0][0].onerror({error:"audio-busy"}))
  expect(result.current.talking).toBe(false)
})
