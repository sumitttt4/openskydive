export type Engine="default"|"vosk"|"deepgram"
export class Results {
  private pending:string[]=[]
  read(msg:any){
    if(typeof msg.text==="string")return {final:msg.text.trim()}
    if(typeof msg.partial==="string")return {partial:msg.partial}
    const text=msg.channel?.alternatives?.[0]?.transcript
    if(typeof text!=="string")return {}
    if(!msg.is_final)return {partial:text}
    if(text)this.pending.push(text)
    if(!msg.speech_final)return {}
    return {final:this.pending.splice(0).join(" ")}
  }
}

// A connection belongs to one foreground window. Never replay buffered audio on reconnect.
export class StreamSpeech {
  private ws?:WebSocket
  private timer?:number
  private failures=0
  private lastVoice=0
  constructor(private engine:Engine,private key:string,private onFinal:(text:string,time:number)=>void,
    private status:(text:string)=>void,private fail:()=>void,
    private interim?:(text:string)=>void){}
  open(){
    const local=this.engine==="vosk"
    const ws=this.ws=local?new WebSocket("ws://127.0.0.1:2700"):
      new WebSocket("wss://api.deepgram.com/v1/listen?model=nova-3&encoding=linear16&sample_rate=16000&channels=1&interim_results=true&endpointing=180",["token",this.key])
    const results=new Results()
    this.status("Connecting speech…")
    this.lastVoice=0
    this.timer=window.setTimeout(()=>ws.close(),8000)
    ws.onopen=()=>{
      if(ws!==this.ws)return
      clearTimeout(this.timer)
      if(local)ws.send(JSON.stringify({config:{sample_rate:16000}}))
      this.status("Listening")
    }
    ws.onmessage=e=>{
      if(ws!==this.ws)return
      try{
        const msg=JSON.parse(e.data)
        if(msg.type==="Error"||msg.error){ws.close();return}
        const result=results.read(msg)
        if(result.partial){
          this.status(result.partial.slice(0,50))
          if(this.lastVoice)this.interim?.(result.partial)
        }
        if(result.final&&this.lastVoice){
          this.failures=0
          this.onFinal(result.final,this.lastVoice)
          this.lastVoice=0
        }
      }catch{ws.close()}
    }
    ws.onclose=()=>{
      if(ws!==this.ws)return
      clearTimeout(this.timer)
      this.ws=undefined
      if(++this.failures>2){this.fail();return}
      this.status("Reconnecting speech…")
      this.timer=window.setTimeout(()=>this.open(),500*this.failures)
    }
  }
  push(frame:Float32Array,voice:boolean,lag=0){
    const ws=this.ws
    if(!ws||ws.readyState!==WebSocket.OPEN)return
    if(ws.bufferedAmount>32000){ws.close();return}
    if(voice)this.lastVoice=performance.now()-lag
    ws.send(Int16Array.from(frame,x=>Math.round(Math.max(-1,Math.min(1,x))*32767)))
  }
  close(){
    clearTimeout(this.timer)
    const ws=this.ws
    this.ws=undefined
    ws?.close()
  }
}
