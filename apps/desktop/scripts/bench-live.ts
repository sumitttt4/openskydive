// From apps/desktop: npx vite-node scripts/bench-live.ts
// Isolate JS audio collection and serialization. No network, ASR or Windows input.
import { SpeechGate, pcm64 } from "../src/live"
const frames=Array.from({length:100},(_,n)=>Float32Array.from({length:320},(_,i)=>
  n<90 ? .18*Math.sin((n*320+i)*Math.PI*440/8000) : 0))
function original(){
  const framesIn:Float32Array[]=[]
  let voiced=0,quiet=0
  for(const frame of frames){
    let energy=0
    for(const v of frame)energy+=v*v
    framesIn.push(frame)
    if(energy/frame.length>.00016){voiced++;quiet=0}
    else if(voiced)quiet++
    if(quiet===10)return JSON.stringify({samples:framesIn.flatMap(f=>Array.from(f))})
  }
  throw Error("missing original clip")
}
function current(){
  const gate=new SpeechGate()
  for(const frame of frames){
    const samples=gate.push(frame)
    if(samples)return JSON.stringify({pcm:pcm64(samples)})
  }
  throw Error("missing clip")
}
const runs=[original,current],times:number[][]=[[],[]]
for(let i=0;i<220;i++){
  for(const j of i%2?[0,1]:[1,0]){
    const start=performance.now()
    const result=runs[j]()
    const elapsed=performance.now()-start
    if(i>=20)times[j].push(elapsed)
    if(!i)console.log(runs[j].name,result.length,"bytes")
  }
}
for(let i=0;i<2;i++){
  const t=times[i].sort((a,b)=>a-b)
  console.log(runs[i].name,t.length,"samples · median",t[99].toFixed(2),"ms · p95",t[189].toFixed(2),"ms")
}
