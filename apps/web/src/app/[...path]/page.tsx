import {notFound} from "next/navigation";
import {pages,posts,routes} from "../content";
import {PageHero} from "../PageHero";
import {DownloadPanel,ReleaseStatus} from "../Site";
import {Reading} from "../Resources";
import {PromptEditor,WorkflowLibrary} from "../WorkflowLibrary";
export const dynamicParams=false;
export function generateStaticParams(){return routes.map(r=>({path:r.split("/")}))}
type Props={params:Promise<{path:string[]}>};
function lookup(route:string){
  const post=posts.find(p=>"blog/"+p.slug===route);
  if(post)return post;
  if(!routes.includes(route))notFound();
  const [title,intro,sections]=pages[route];
  return {title,intro,sections,category:"OpenSkydive"};
}
export async function generateMetadata({params}:Props){
  const route=(await params).path.join("/");
  const {title,intro}=lookup(route);
  const fullTitle=title+" | OpenSkydive";
  return {
    title:fullTitle,
    description:intro,
    alternates:{canonical:"/"+route,types:{"application/rss+xml":"/feed.xml"}},
    openGraph:{
      type:route.startsWith("blog/")?"article":"website",
      siteName:"OpenSkydive",
      url:"/"+route,
      title:fullTitle,
      description:intro,
      images:[{url:"/og.png?v=2",width:1200,height:630,alt:"Let go of the mouse. A mouse cursor coming down on an orange parachute."}],
    },
    twitter:{
      card:"summary_large_image",
      title:fullTitle,
      description:intro,
      images:["/og.png?v=2"],
    },
  };
}
export default async function Page({params}:Props){
  const route=(await params).path.join("/");
  const {title,intro,sections,category}=lookup(route);
  const story=route.startsWith("blog/");
  const workflow=route.startsWith("workflows/");
  const related=workflow?["workflows","docs/getting-started"]:route==="docs"?["docs/getting-started","windows-062","windows-04","windows-03","download","providers","workflows","privacy","security"]:route==="download"?["windows-062","privacy","security","docs/getting-started"]:route==="privacy"?["security","providers","download"]:route==="security"?["privacy","providers","download"]:story?["workflows","providers","download","blog"]:["docs/getting-started","providers","download"].filter(r=>r!==route);
  const parent = workflow ? ["Workflow library", "/workflows"]
    : story ? ["Blog · " + category, "/blog"]
    : route.startsWith("windows-") || route.startsWith("docs/") ? ["Documentation", "/docs"]
    : ["OpenSkydive", "/"];
  const hero = <PageHero title={title} label={parent[0]} href={parent[1]}/>;
  if(route==="workflows")return <>{hero}<div className="workflowPage"><WorkflowLibrary/></div></>;
  return <>{hero}
  <div className={"inner "+(story?"story":"")}>
    {workflow?<PromptEditor title={title} task={intro}/>:<p className="lead">{intro}</p>}
    {route==="windows-062"&&<ReleaseStatus/>}
    {route==="download"&&<DownloadPanel/>}
    {route==="blog"?<Reading index/>:<>
      <div className="prose">{sections.map(([label,text],i)=><section key={label} id={route==="providers"?["codex","acp","local","cloud","custom","plan"][i]:undefined}><h2>{label}</h2><p>{text}</p></section>)}</div>
      {route==="security"&&<a href="https://github.com/sumitttt4/openskydive/security">Repository security ↗</a>}
      <div className="more">{related.map(r=><a href={"/"+r} key={r}>{pages[r][0]}<span>→</span></a>)}</div>
    </>}
  </div></>
}
