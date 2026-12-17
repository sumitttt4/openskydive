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

export interface ReleaseAsset {
  name: string;
  size: number;
  url: string;
}

export interface ReleaseState {
  beta: boolean;
  loaded: boolean;
  available: boolean;
  version: string;
  exe: ReleaseAsset | null;
  msi: ReleaseAsset | null;
  checksumsUrl: string;
  installer: string;
  releaseName: string;
}

function formatSize(bytes: number) {
  return bytes > 0 ? (bytes / 1048576).toFixed(1) + " MB" : "";
}

export function useRelease(): ReleaseState {
  const [state, setState] = useState<ReleaseState>({
    beta: false,
    loaded: false,
    available: false,
    version: "",
    exe: null,
    msi: null,
    checksumsUrl: "",
    installer: "/download/windows",
    releaseName: "",
  });

  useEffect(() => {
    const controller = new AbortController();
    fetch("/api/release", { signal: controller.signal })
      .then((response) => (response.ok ? response.json() : null))
      .then((response) => {
        const beta = response?.available === false && !!response.beta;
        const data = beta ? response.beta : response;
        if (controller.signal.aborted) return;
        if ((beta || data?.available) && data.exe && data.msi && data.checksumsUrl) {
          const primary: ReleaseAsset = data.exe ?? data.msi;
          const ext = primary.name.split(".").pop()?.toUpperCase() || "EXE";
          const label = [data.version, ext, formatSize(primary.size)].filter(Boolean).join(" · ");
          setState({
            loaded: true,
            available: true,
            beta,
            version: data.version || "",
            exe: data.exe ?? null,
            msi: data.msi ?? null,
            checksumsUrl: typeof data.checksumsUrl === "string" ? data.checksumsUrl : "",
            installer: primary.url || "/download/windows",
            releaseName: label,
          });
        } else {
          setState((prev) => ({ ...prev, loaded: true, available: false }));
        }
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setState((prev) => ({ ...prev, loaded: true }));
        }
      });
    return () => controller.abort();
  }, []);

  return state;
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
  ["Trust",["Privacy","/privacy"],["Terms","/terms"],["Security","/security"],["Apache 2.0 ↗",repo+"/blob/main/LICENSE"]]
] as const;
export function Footer(){
  return <footer>
    <section className="macInvite" id="macos">
      <div><small><i/>Looking for contributors</small><h2>OpenSkydive for Mac</h2>
      <p>I don’t have a Mac to build and test on. If you have one and want to help bring OpenSkydive to macOS, I’d love to work with you.</p></div>
      <div className="macContact"><a href="mailto:sumitsharma9128@gmail.com?subject=Helping%20with%20OpenSkydive%20for%20Mac">Email me <ArrowUpRight size={16}/></a></div>
    </section>
    <div className="footerGrid">
      <div><Brand/><p>An open-source desktop assistant<br/>for Windows.</p><a href="/download" className="footDownload"><Download size={15}/>Windows releases</a></div>
      {groups.map(([title,...items])=><div key={title}><small>{title}</small>{items.map(([label,url])=><a key={url} href={url}>{label}</a>)}</div>)}
    </div>
    <div className="wordmark" aria-hidden="true">OpenSkydive</div>
    <div className="baseline"><span>© 2026 OpenSkydive</span><a href="#top">Back to top ↑</a></div>
  </footer>
}
export function DownloadPanel(){
  const {beta,loaded,available,exe,msi,checksumsUrl,installer,releaseName}=useRelease();
  const showDirect = loaded && available && !!exe;
  return <div className="releaseBox"><small><i/>Windows · x64</small>
    {beta && <p><strong>Unsigned beta.</strong> For isolated testing only. Windows cannot verify the publisher. Respect any browser or Windows block.</p>}
    <div className="links">
      {showDirect ? (
        <a className="primary" href={exe?.url || installer} download={exe?.name || true}><Download size={17}/>{beta ? "Download unsigned beta (.exe)" : "Download for Windows (.exe)"}</a>
      ) : (
        <span className="primary disabledBtn"><Download size={17}/>{loaded ? "No public installer yet" : "Checking release…"}</span>
      )}
      {msi && <a className="secondaryBtn" href={msi.url} download={msi.name}><Download size={16}/>Windows Installer (.msi)</a>}
      {checksumsUrl && <a className="checksumLink" href={checksumsUrl} download="SHA256SUMS.txt">SHA-256 checksums</a>}
    </div>
    <a className="macLink" href="#macos">On a Mac? Help build the macOS version ↓</a>
    <p role="status">
      {releaseName
        ? `${releaseName} · ${beta ? "Unsigned · GitHub Releases" : "Direct download from openskydive.live"}`
        : !loaded
          ? "Windows 10/11 (x64) · Direct installer download"
          : "No public build could be confirmed. Try the interactive demo on the homepage or check back for the Windows beta."}
    </p>
  </div>
}
