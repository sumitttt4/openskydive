import {useState} from "react"
import {setWakeName,wakeName,wakeNameIssue} from "../wakeName"

/** Lets you call OpenSkydive by your own name for it. */
export function WakeName({disabled,onChange}:{disabled?:boolean,onChange:(name:string)=>void}){
  const [name,setName]=useState(wakeName)
  const [issue,setIssue]=useState("")
  function save(){
    const problem=name.trim()?wakeNameIssue(name):null
    setIssue(problem??"")
    if(problem)return
    setWakeName(name)
    setName(wakeName());onChange(wakeName())
  }
  return <label className="setRow">
    <div><strong>Name to call</strong>
      <p>{issue?<span role="alert">{issue}</span>:"Say “Hey” and this name. Uncommon names of two or more syllables work best. “Hey Skydive” always works too."}</p></div>
    <input type="text" aria-label="Name to call" className="setControl" value={name} maxLength={20} disabled={disabled} spellCheck={false}
      onChange={e=>setName(e.target.value)} onBlur={save} onKeyDown={e=>{if(e.key==="Enter")e.currentTarget.blur()}}/>
  </label>
}
