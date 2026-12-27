// Test entry only. Vite never imports it from the shipping dashboard.
import ReactDOM from "react-dom/client"
import {invoke} from "@tauri-apps/api/core"
import {emit} from "@tauri-apps/api/event"
import {Standby} from "../../src/components/Standby"
import {setWakeName} from "../../src/wakeName"
import positive from "./addressed.wav?url"
import negative from "./background.wav?url"

const stats={frames:0, retries:0, starts:0, stops:0, issued:0, background:0,
  accepted:0, wrong:0, duplicates:0, missed:0, seconds:0, lastMs:0, maxGapMs:0, p95Ms:0, done:0, error:0}
const send=()=>emit("voice-soak",stats)

async function run(){
  const settings=await invoke<Record<string,unknown>>("get_settings")
  await invoke("update_settings",{settings:{...settings,activeModelId:"moonshine-base-en",language:"en",wakeWord:true}})
  setWakeName("Jarvis")
  const ctx=new AudioContext({sampleRate:16000})
  await ctx.resume()
  const clip=async(url:string)=>ctx.decodeAudioData(await (await fetch(url)).arrayBuffer())
  const [addressed,background]=await Promise.all([clip(positive),clip(negative)])
  const bus=ctx.createGain()
  const sink=ctx.createMediaStreamDestination()
  bus.connect(sink)
  // Inject the fixtures at the microphone boundary. No microphone is opened.
  Object.defineProperty(navigator,"mediaDevices",{value:{
    getUserMedia:async()=>{stats.starts++;return sink.stream.clone()}
  }})
  const latencies:number[]=[]
  let last=0,end=0,waiting=false,received=false
  const start=performance.now()
  const root=ReactDOM.createRoot(document.getElementById("root")!)
  root.render(<Standby available keepOn name="Jarvis" onRetry={()=>stats.retries++}
    onActive={active=>{if(!active)stats.stops++}}
    onFrame={()=>{
      const now=performance.now()
      if(last)stats.maxGapMs=Math.max(stats.maxGapMs,Math.round(now-last))
      last=now
      stats.frames++
    }}
    onTiming={at=>{end=at}}
    draft={task=>{
      if(!waiting||!/^next tab[.!?,]*$/i.test(task.trim())){stats.wrong++;return}
      if(received){stats.duplicates++;return}
      received=true
      stats.accepted++
      stats.lastMs=Math.round(performance.now()-end)
      latencies.push(stats.lastMs)
      const sorted=[...latencies].sort((a,b)=>a-b)
      stats.p95Ms=sorted[Math.ceil(sorted.length*.95)-1]
    }}/>)
  const waitUntil=async(seconds:number)=>{
    await new Promise(resolve=>setTimeout(resolve,Math.max(0,start+seconds*1000-performance.now())))
    stats.seconds=Math.round((performance.now()-start)/1000)
  }
  function play(buffer:AudioBuffer){
    const source=ctx.createBufferSource()
    source.buffer=buffer
    source.connect(bus)
    source.onended=()=>source.disconnect()
    source.start()
  }
  await waitUntil(5)
  await send()
  for(let minute=0;minute<30;minute++){
    await waitUntil(minute*60+10)
    waiting=true
    received=false
    stats.issued++
    play(addressed)
    await waitUntil(minute*60+22)
    if(!received)stats.missed++
    waiting=false
    await send()
    await waitUntil(minute*60+35)
    stats.background++
    play(background)
    await waitUntil(minute*60+52)
    await send()
  }
  await waitUntil(1800)
  await emit("standby://stop",null)
  await waitUntil(1802)
  stats.done=1
  await send()
  root.unmount()
  await ctx.close()
}

if(!location.search)run().catch(()=>{stats.error=1;void send()})
