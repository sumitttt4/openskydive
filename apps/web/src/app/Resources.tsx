import {posts} from "./content";
import {ArrowUpRight, Mic, ListChecks, ScanEye, TextCursorInput} from "lucide-react";
export function Reading({index=false}){
  return <section className="reading">
    {!index&&<><small><i/>From the blog</small><h2>Field notes.</h2></>}
    <div className="stories">{posts.slice(0,index?posts.length:3).map(({slug,title,category,sections},n)=>{
      const Icon=[Mic,ListChecks,ScanEye,TextCursorInput][n%4];
      return <a href={"/blog/"+slug} key={slug}>
        <div className={"cover c"+n}><Icon size={62} strokeWidth={1.25}/></div>
        <small>{category} · {Math.ceil(sections.flat().join(" ").split(" ").length/200)} min</small>
        <div>{title}<ArrowUpRight size={21}/></div>
      </a>
    })}</div>
  </section>
}
export function FAQ(){
  return <section id="faq"><div><small><i/>FAQ</small><h2>Before you start.</h2></div>
    <div>{[
      ["Do I need an API key?","The scripted demo needs no key. For a real task you can use a local vision model or connect a hosted provider. Hosted usage may cost money."],
      ["Does the website control my computer?","No. The homepage shows a simulation. Desktop control requires the Windows app."],
      ["Will my screen leave my PC?","Hosted models can receive screenshots even in Dry-Run. For local processing, use a model running entirely on your PC."],
      ["How do I stop a task?","Press Esc twice quickly to stop a run. Check the active window and any changes before starting again."],
      ["Can I use my ChatGPT subscription?","The Windows beta can use your ChatGPT sign-in through Codex. Codex plan limits apply. OpenAI API requests are billed separately."]
    ].map(([q,a])=><details key={q}><summary>{q}</summary><p>{a}</p></details>)}
    <a href="/docs">Browse documentation →</a></div>
  </section>
}
