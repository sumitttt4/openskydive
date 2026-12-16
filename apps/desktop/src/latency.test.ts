import {it,expect} from "vitest"
import {Latency,type Stats} from "./latency"
import {pcm64} from "./live"

it("times the first matching action even when it precedes the start reply",()=>{
  let stats:Stats={}
  const bench=new Latency(s=>stats=s)
  const event={runId:"a",capture:18,response:280,elapsed:520,input:4}
  bench.action(event,910)
  bench.submitted("b",0)
  expect(stats.action).toBeUndefined()
  bench.submitted("a",100)
  bench.action(event,960)
  expect(stats.action).toEqual({last:810,p95:810,n:1})
  expect(stats.response?.last).toBe(280)
  expect(stats.navigation).toBeUndefined()
})
it("keeps the most recent 50 samples and ignores invalid observations",()=>{
  let stats:Stats={}
  const bench=new Latency(s=>stats=s)
  for(let i=0;i<=50;i++)bench.record("speech",i)
  bench.record("speech",-1)
  bench.record("speech",NaN)
  expect(stats.speech).toEqual({last:50,p95:48,n:50})
})
it("encodes a full 15 second clip without spreading it onto the stack",()=>{
  expect(pcm64(new Float32Array(240000))).toHaveLength(640000)
})
