"use client";
import {useState,useEffect} from "react";
import {Star,Github,ArrowUpRight,Download,Menu,X} from "lucide-react";
const repo = "https://github.com/sumitttt4/openskydive";
const api = "https://api.github.com/repos/sumitttt4/openskydive";

function Brand() {
  return <a className="brand" href="/"><img src="/mark.svg" alt="" width="36" height="36"/>OpenSkydive</a>;
}

function GitHubLink() {
  const [stars, setStars] = useState<number | null>(null);
  useEffect(() => {
    let last = 0;
    const controller = new AbortController();
    async function refresh() {
      if (document.hidden || Date.now() - last < 90000) return;
      last = Date.now();
      try {
        const response = await fetch(api, { signal: controller.signal, cache: "no-cache" });
        if (!response.ok) return;
        const count = (await response.json()).stargazers_count;
        if (Number.isSafeInteger(count) && count >= 0) setStars(count);
      } catch { /* Preserve the last known count during outages. */ }
    }
    refresh();
    const timer = window.setInterval(refresh, 120000);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      controller.abort();
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, []);
  return <a className="source" href={repo} target="_blank" rel="noreferrer" aria-label={stars === null ? "Open GitHub" : stars + " stars on GitHub"}>
    <Github size={17}/><span className="ghLabel">GitHub</span>
    {stars === null ? <ArrowUpRight size={15}/> : <span className="stars"><Star size={14}/>{stars.toLocaleString("en-US")}</span>}
  </a>;
}

export function useRelease(){
  const [installer, setInstaller] = useState("");
  const [noRelease, setNoRelease] = useState(false);
  const [releaseName, setReleaseName] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    fetch(api + "/releases/latest", { signal: controller.signal })
      .then(response => {
        if (response.status === 404) setNoRelease(true);
        return response.ok ? response.json() : null;
      })
      .then(release => {
        const files = Array.isArray(release?.assets) ? release.assets : [];
        const asset = files.find((item: { name: string }) => /(?:x64|amd64).*setup\.exe$/i.test(item.name))
          ?? files.find((item: { name: string }) => /(?:x64|amd64).*\.msi$/i.test(item.name));
        const url = asset?.browser_download_url;
        if (!controller.signal.aborted && typeof url === "string" && url.startsWith(repo + "/releases/download/") && /\.(exe|msi)$/i.test(url) && asset.state === "uploaded" && asset.size > 0) {
          setInstaller(url);
          setReleaseName([release.tag_name, asset.name.split(".").pop().toUpperCase(), asset.size ? (asset.size / 1048576).toFixed(1) + " MB" : ""].filter(Boolean).join(" · "));
        } else if(release) setNoRelease(true);
      }).catch(() => { /* Keep the releases link available offline or when rate limited. */ });
    return () => controller.abort();
  }, []);
  return {installer,noRelease,releaseName};
}
const links=[["Demo","/#demo"],["Workflows","/workflows"],["Providers","/providers"],["Docs","/docs"],["Blog","/blog"],["Download","/download"]];
export function Header(){
  const [opened,toggle]=useState(false);
  return <header onKeyDown={e=>{if(e.key==="Escape")toggle(false)}}>
    <Brand/>
    <nav id="navigation" className={opened?"shown":""}>
      {links.map(([name,url])=><a key={url} href={url} onClick={()=>toggle(false)}>{name}</a>)}
    </nav>
    <GitHubLink/>
    <button className="menuBtn" aria-expanded={opened} aria-controls="navigation" aria-label="Menu" onClick={()=>toggle(!opened)}>{opened?<X/>:<Menu/>}</button>
  </header>
}
const groups=[
  ["Product",["Windows download","/download"],["Interactive demo","/#demo"],["Providers","/providers"],["Workflows","/workflows"]],
  ["Learn",["Documentation","/docs"],["Getting started","/docs/getting-started"],["Blog","/blog"],["FAQ","/#faq"]],
  ["Project",["GitHub ↗",repo],["Release notes ↗",repo+"/releases"],["Report an issue ↗",repo+"/issues/new"],["RSS feed","/feed.xml"]],
  ["Trust",["Privacy","/privacy"],["Security","/security"],["Apache 2.0 ↗",repo+"/blob/main/LICENSE"]]
] as const;
export function Footer(){
  return <footer>
    <section className="macInvite" id="macos">
      <div><small><i/>Coming soon</small><h2>OpenSkydive for Mac</h2>
      <p>I don’t have a Mac to build and test on. If you have one and want to help bring OpenSkydive to macOS, I’d love to work with you.</p></div>
      <div className="macContact"><a href="mailto:sumitsharma9128@gmail.com?subject=Helping%20with%20OpenSkydive%20for%20Mac">Email me <ArrowUpRight size={16}/></a>
        <span>sumitsharma9128@gmail.com</span></div>
    </section>
    <div className="footerGrid">
      <div><Brand/><p>An open-source desktop assistant<br/>for Windows.</p><a href="/download" className="footDownload"><Download size={15}/>Get OpenSkydive</a></div>
      {groups.map(([title,...items])=><div key={title}><small>{title}</small>{items.map(([label,url])=><a key={url} href={url}>{label}</a>)}</div>)}
    </div>
    <div className="wordmark" aria-hidden="true">OpenSkydive</div>
    <div className="baseline"><span>© 2026 OpenSkydive</span><a href="#top">Back to top ↑</a></div>
  </footer>
}
export function DownloadPanel(){
  const {installer,noRelease,releaseName}=useRelease();
  return <div className="releaseBox"><small><i/>Windows · x64</small>
    <div className="links"><a className="primary" href={installer||repo+"/releases"}><Download size={17}/>{installer?"Download for Windows":"Check GitHub releases"}</a>
    <a href={repo+"#local-development-on-windows"}>Build from source ↗</a></div>
    <a className="macLink" href="#macos">On a Mac? Help build the macOS version ↓</a>
    <p role="status">{releaseName||(noRelease?"No x64 installer found in the latest release. Check earlier releases or build from source.":"Use GitHub Releases to check available installers and versions.")}</p>
  </div>
}
