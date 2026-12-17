import {it,expect} from "vitest"
import {parseReminder,stepEntry} from "./assistant"
import {route} from "./companion"
import type {AgentStepEvent} from "./types"

it("schedules spoken and typed reminders without treating arbitrary prompts as timers",()=>{
 expect(parseReminder("remind me in five minutes to stretch",1000)?.due).toBe(301000)
 expect(parseReminder("Remind me in 2 hours to call",1000)?.title).toBe("call")
 for(const s of ["remind me in 0 minutes to stop","remind me in 999 hours to go","don't remind me in 1 minute to go","remind me tomorrow"])expect(parseReminder(s,0)).toBeNull()
})
it("does not store keys, labels or text in step history",()=>{
 const row=stepEntry({raw:'type("private")',detail:"private",label:"private",runId:"id",stepIndex:3,status:"executed",dispatchMs:4} as AgentStepEvent)
 expect(JSON.stringify(row)).not.toContain("private")
 expect(row.event).toBe("type · executed")
})
it("allows stop task without a wake word and gates reminders",()=>{
 expect(route("Stop task!",{wake:true})).toBe("stop task")
 expect(route("remind me in ten seconds to stretch",{wake:true})).toBe("")
 expect(route("Hey Skydive, remind me in ten seconds to stretch",{wake:true})).toContain("remind me")
})

it("ends an idle Live session and cancels pending timers on stop",async()=>{
 const {vi}=await import("vitest")
 const {LiveSession}=await import("./live")
 vi.useFakeTimers()
 try{
   const ended=vi.fn()
   const session=new LiveSession(()=>{},ended,{idleMinutes:1})
   const control=session as unknown as {renew():void}
   control.renew()
   vi.advanceTimersByTime(59000)
   control.renew()
   vi.advanceTimersByTime(59000)
   expect(ended).not.toHaveBeenCalled()
   vi.advanceTimersByTime(1000)
   expect(ended).toHaveBeenCalledWith("Live ended after inactivity")
   session.stop()
   expect(ended).toHaveBeenCalledTimes(1)
 }finally{vi.useRealTimers()}
})

it("standby accepts only an explicit wake phrase and never converts casual speech",async()=>{
 const {wakeDraft}=await import("./components/Standby")
 expect(wakeDraft("Hey, Skydive! Open notes")).toBe("Open notes")
 expect(wakeDraft("Hey Skydive")).toBe("")
 for(const phrase of ["left","Skydive","Hey Skydiver type now","I said hey skydive"])expect(wakeDraft(phrase)).toBeNull()
})
it("interrupts spoken output without turning overlapping speech into an action",async()=>{
 const {vi}=await import("vitest")
 const {LiveSession}=await import("./live")
 const report=vi.fn()
 const session=new LiveSession(report,()=>{})
 const control=session as unknown as {focus:boolean,reading:boolean,lastFocusCheck:number,audio:(frame:Float32Array)=>void,gate:{frames:unknown[]}}
 control.focus=true
 control.reading=true
 control.lastFocusCheck=performance.now()
 for(let i=0;i<12;i++)control.audio(new Float32Array(320).fill(.2))
 expect(control.reading).toBe(false)
 expect(control.gate.frames.length).toBe(0)
 expect(report).toHaveBeenCalledWith(expect.stringContaining("Readback stopped"))
})
