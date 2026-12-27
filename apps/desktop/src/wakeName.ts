/** The name you call after "Hey". "Hey Skydive" always works too. */
const KEY="os.wakeName"
const letters=(s:string)=>s.normalize("NFD").toLowerCase().replace(/[^\p{L}\p{N}]/gu,"")

export const wakeName=()=>localStorage.getItem(KEY)||"Skydive"

/** Null when it can be used, otherwise what is wrong with it. */
export function wakeNameIssue(name:string){
  const words=name.trim().split(/\s+/)
  if(!/^[\p{L}\p{M}' -]+$/u.test(name.trim()))return "Use letters only."
  if(words.length>2||name.trim().length>20)return "Use one or two short words."
  if(letters(name).length<3)return "Use at least three letters, so it isn’t heard by mistake."
  return null
}
export function setWakeName(name:string){
  const clean=name.trim().replace(/\s+/g," ")
  if(!clean||letters(clean)==="skydive")localStorage.removeItem(KEY)
  else localStorage.setItem(KEY,clean)
}

function distance(a:string,b:string){
  let row=Array.from({length:b.length+1},(_,i)=>i)
  for(let i=1;i<=a.length;i++){
    const next=[i]
    for(let j=1;j<=b.length;j++)next[j]=Math.min(row[j]+1,next[j-1]+1,row[j-1]+(a[i-1]===b[j-1]?0:1))
    row=next
  }
  return row[b.length]
}

/** What follows "Hey <name>": null when it wasn't said, "" when nothing followed it. */
export function afterWake(text:string,name=wakeName()){
  const said=text.trim()
    .replace(/^(?:हे|हेलो|हाय)(?=[,.!।\s])/u,"Hey")
    .replace(/^hey[,.!।\s]+स्काई\s*डाइव(?=[,!.?।:\s-]|$)[,!.?।:\s-]*/iu,"Hey Skydive ")
    .replace(/^hey[,.!।\s]+जार्विस(?=[,!.?।:\s-]|$)[,!.?।:\s-]*/iu,"Hey Jarvis ")
  const standard=/^hey[,.!\s]+sky[\s-]*dive\b[,!.?:\s-]*(.*)$/i.exec(said)
  if(standard)return standard[1].trim()
  const want=letters(name)
  if(!want||want==="skydive")return null
  const hey=/^(?:hey|hay)[,.!\s]+/i.exec(said)
  if(!hey)return null
  // Speech models spell names their own way ("Jarvis", "Jarvas", "Jar vis"), so allow a near match.
  const allowed=want.length<5?0:want.length<8?1:2
  const rest=said.slice(hey[0].length)
  let best:{off:number,end:number}|null=null
  const word=/\S+/g
  for(let i=0,heard="",m=word.exec(rest);m&&i<3;i++,m=word.exec(rest)){
    heard+=letters(m[0])
    const off=distance(heard,want)
    if(off<=allowed&&(!best||off<best.off))best={off,end:m.index+m[0].length}
  }
  return best?rest.slice(best.end).replace(/^[,!.?:\s-]+/,"").trim():null
}

// Only entire, addressed control phrases can change listening or playback.
export function voiceControl(raw:string){
  const phrase=raw.trim().toLowerCase().replace(/[.!?।]+$/,"").trim()
  switch(phrase){
    case "रुको": case "रुक जाओ": case "रोक दो": case "ruko": case "ruk jao": return "stop"
    case "चुप हो जाओ": case "बोलना बंद करो": case "chup ho jao": case "bolna band karo": return "stop speaking"
    case "सुनना बंद करो": case "sunna band karo": return "stop listening"
    case "काम रोक दो": case "kaam rok do": return "stop task"
    case "जारी रखो": case "jaari rakho": return "continue"
    default: return raw
  }
}
