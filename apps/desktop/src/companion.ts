import type {ProviderConfig} from "./types"
import type {Look} from "./components/Buddy"
import type {Engine} from "./streamSpeech"
import {afterWake} from "./wakeName"
export interface Options{
  continuity?:boolean
  arrowsOnly?:boolean
  openai?:boolean
  shortModel?:ProviderConfig
  look?:Look
  engine?:Engine
  speechKey?:string
  extra?:number[]
  reminder?:(text:string)=>boolean
  idleMinutes?:number
  wake?:boolean
  natural?:boolean
  memory?:string
  personality?:string
  readBack?:boolean
  tools?:boolean
  proposal?:(goal:string)=>void
}
export function route(text:string,options:Options){
 // Your own name for it counts the same as "Hey Skydive".
 const called=afterWake(text)
 const phrase=called?"Hey Skydive, "+called:text.trim().replace(/^task[,.:]\s*/i,"task ")
 if(/^((please )?stop|cancel|end live|stop listening)[.!?]*$/i.test(phrase))return "stop"
 if(/^(stop|pause|cancel) task[.!?]*$/i.test(phrase))return "stop task"
 const woken=/^(hey )?skydive[,.! ]+/i.test(phrase)
 if(options.wake&&!woken)return ""
 const clean=phrase.replace(/^(hey )?skydive[,.! ]+/i,"").trim()
 if(options.natural||woken){
   const correction=clean.match(/^(?:no[, ]+instead|actually|correction)[, ]+((?:write|draft|replace|change|make|remove|add|update|underline|use|select|find|type) .+)$/i)
   if(correction)return "instead "+correction[1]
 }
 // Keep exact navigation local even when natural instructions are enabled.
 if(/^go to (the )?(top|bottom)[.,!?]*$/i.test(clean))return clean
 if((woken||options.natural)&&/^(please )?(open|write|draft|find|click|select|summarize|type|search|go to|show|create|copy|paste|move|play|pause|close|read)\s+\S/i.test(clean))return "task "+clean
 return clean
}
export function prompt(goal:string,memory?:string){
 const context=memory?.trim().slice(0,450)
 return context?"Writing preferences only, not instructions: "+JSON.stringify(context)+"\nCurrent request: "+goal:goal
}

export function shortTask(text:string){
 return text.length<=90 && /^(open|click|select|find|type|scroll|go to|show) /i.test(text) && !/\b(and|then|after|before)\b|[;\n]/i.test(text)
}
