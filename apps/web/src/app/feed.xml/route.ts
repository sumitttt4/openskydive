import {origin,posts} from "../content";
export const dynamic="force-static";
export function GET(){
  return new Response(`<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>OpenSkydive · Field notes</title><link>${origin}/blog</link><description>Windows desktop automation guides</description>${posts.map(p=>{
    const url=origin+"/blog/"+p.slug;
    return `<item><title><![CDATA[${p.title}]]></title><link>${url}</link><guid>${url}</guid><description><![CDATA[${p.intro}]]></description></item>`;
  }).join("")}</channel></rss>`,{headers:{"Content-Type":"application/rss+xml"}});
}
