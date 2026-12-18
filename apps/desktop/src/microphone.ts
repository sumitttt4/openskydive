export async function openMic(device:string,cancelled:()=>boolean){
  const audio={channelCount:1,echoCancellation:true,noiseSuppression:true,autoGainControl:true}
  if(!device||device==="default")return navigator.mediaDevices.getUserMedia({audio})
  const find=async()=>(await navigator.mediaDevices.enumerateDevices()).filter(d=>
    d.kind==="audioinput" && !["default","communications"].includes(d.deviceId)
    && d.label.replace(/ \([0-9a-f]{4}:[0-9a-f]{4}\)$/i,"").trim().toLowerCase()===device.trim().toLowerCase())
  let matches=await find()
  if(cancelled()) throw Error("Stopped")
  if(!matches.length){
    // Permission reveals device labels. No audio from this stream enters the recognizer.
    const probe=await navigator.mediaDevices.getUserMedia({audio})
    try{matches=await find()}finally{probe.getTracks().forEach(t=>t.stop())}
  }
  if(cancelled()) throw Error("Stopped")
  if(matches.length!==1)throw Error("Selected microphone unavailable or ambiguous. Choose System default in Voice.")
  return navigator.mediaDevices.getUserMedia({audio:{...audio,deviceId:{exact:matches[0].deviceId}}})
}
