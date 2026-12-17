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
