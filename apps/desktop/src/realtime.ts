import {invoke} from "@tauri-apps/api/core"

// Send the worklet's focus-checked audio rather than attaching an always-on mic track.
export class RealtimeCall {
  private peer=new RTCPeerConnection()
  private channel=this.peer.createDataChannel("oai-events")
  private output=new Audio()
  private destination:MediaStreamAudioDestinationNode
  private closed=false
  private cursor=0
  private gain:GainNode
  private timer?:number
  speaking=false
  constructor(private ctx:AudioContext,private fail:(reason:string)=>void){
    this.destination=ctx.createMediaStreamDestination()
    this.gain=ctx.createGain()
    this.gain.connect(this.destination)
    this.focus(false)
    this.peer.addTrack(this.destination.stream.getAudioTracks()[0],this.destination.stream)
  }
  focus(on:boolean){
    this.output.muted=!on
    this.gain.gain.value=on?1:0
    if(!on)this.speaking=false
  }
  async start(key:string,model:string,style:string,ready:()=>void,say:(on:boolean)=>void){
    this.peer.ontrack=e=>{
      this.output.srcObject=e.streams[0]??new MediaStream([e.track])
      void this.output.play().catch(()=>this.fail("Allow audio playback for Live"))
    }
    this.timer=window.setTimeout(()=>this.fail("OpenAI connection timed out"),20000)
    this.channel.onopen=()=>{clearTimeout(this.timer);ready()}
    this.channel.onclose=()=>{if(!this.closed)this.fail("OpenAI session ended")}
    this.channel.onmessage=e=>{
      if(this.closed)return
      try{
        const {type}=JSON.parse(e.data)
        if(type==="error"){this.fail("OpenAI rejected a Live event");return}
        if(type==="output_audio_buffer.started"||type==="output_audio_buffer.stopped"||type==="output_audio_buffer.cleared"){
          this.speaking=type==="output_audio_buffer.started"
          if(!this.output.muted)say(this.speaking)
        }
      }catch{this.fail("Invalid OpenAI event")}
    }
    const offer=await this.peer.createOffer()
    if(this.closed)return
    await this.peer.setLocalDescription(offer)
    if(this.closed)return
    const sdp=await invoke<string>("live_offer",{key,model,style,sdp:offer.sdp})
    if(!this.closed)await this.peer.setRemoteDescription({type:"answer",sdp})
  }
  audio(frame:Float32Array){
    if(this.channel.readyState!=="open"||this.output.muted)return
    const source=this.ctx.createBufferSource()
    source.buffer=this.ctx.createBuffer(1,frame.length,16000)
    source.buffer.getChannelData(0).set(frame)
    source.connect(this.gain)
    this.cursor=Math.max(this.ctx.currentTime,this.cursor)
    if(this.cursor>this.ctx.currentTime+.15)return
    source.start(this.cursor)
    this.cursor+=source.buffer.duration
  }
  image(data:string){
    if(this.channel.readyState!=="open"||this.output.muted)return
    const event=JSON.stringify({type:"conversation.item.create",item:{type:"message",role:"user",content:[{type:"input_image",image_url:"data:image/jpeg;base64,"+data}]}})
    if(event.length>this.peer.sctp!.maxMessageSize){this.fail("Screen image exceeds the OpenAI connection limit");return}
    this.channel.send(event)
  }
  close(){
    this.closed=true
    clearTimeout(this.timer)
    this.channel.close()
    this.peer.close()
    this.output.srcObject=null
    this.destination.stream.getTracks().forEach(t=>t.stop())
    this.gain.disconnect()
  }
}
