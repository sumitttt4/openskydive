"use client";
import {usePathname} from "next/navigation";
import {useState,useEffect,useRef} from "react";
import {Star,Github,ArrowUpRight,Download,Menu,X,Terminal,Copy,Check} from "lucide-react";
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
  android: (ReleaseAsset & { version: string; sha256: string }) | null;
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
    android: null,
  });

  useEffect(() => {
    const controller = new AbortController();
    fetch("/api/release", { signal: controller.signal })
      .then((response) => (response.ok ? response.json() : null))
      .then((response) => {
        const beta = response?.available === false && !!response.beta;
        const data = beta ? response.beta : response;
        if (controller.signal.aborted) return;
        const android = response?.android?.url === "/download/android" ? response.android : null;
        if ((beta || data?.available) && data.exe && data.msi && data.checksumsUrl) {
          const primary: ReleaseAsset = data.exe ?? data.msi;
          const ext = primary.name.split(".").pop()?.toUpperCase() || "EXE";
          const label = [data.version, ext, formatSize(primary.size)].filter(Boolean).join(" · ");
          setState({
            android,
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
          setState((prev) => ({ ...prev, android, loaded: true, available: false }));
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
  const path=usePathname();
  const [opened,toggle]=useState(false);
  return <header onKeyDown={e=>{if(e.key==="Escape")toggle(false)}}>
    <Brand/>
    <nav id="navigation" className={opened?"shown":""}>
      {links.map(([name,url])=><a key={url} href={url} aria-current={path===url?"page":path.startsWith(url+"/")?"location":undefined} onClick={()=>toggle(false)}>{name}</a>)}
    </nav>
    <GitHubLink/>
    <button className="menuBtn" aria-expanded={opened} aria-controls="navigation" aria-label="Menu" onClick={()=>toggle(!opened)}>{opened?<X/>:<Menu/>}</button>
  </header>
}
const groups=[
  ["Product",["Windows download","/download"],["Android download","/download#android"],["Interactive demo","/#demo"],["Providers","/providers"],["Workflows","/workflows"]],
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
export function ReleaseStatus() {
  const {loaded, available, version} = useRelease();
  return <a className="releaseStatus" href="/download" aria-live="polite">
    {available ? "Current Windows download · " + version : loaded ? "Check Windows availability" : "Windows downloads"} →
  </a>;
}

export function CommandInstall({ release, compact = false }: { release: ReleaseState; compact?: boolean }) {
  const { beta, loaded, available, exe, msi } = release;
  const directReady = loaded && available && !!exe;
  const origin = "https://openskydive.live";
  const toAbsolute = (u: string) => (u.startsWith("http://") || u.startsWith("https://") ? u : `${origin}${u}`);
  const exeUrl = directReady
    ? (beta ? toAbsolute(exe!.url) : `${origin}/download/windows`)
    : `${origin}/download/windows`;
  const msiUrl = directReady && msi
    ? (beta ? toAbsolute(msi.url) : `${origin}/download/windows/msi`)
    : `${origin}/download/windows/msi`;

  // Both the preview and stable checksum URLs carry the exact published tag.
  const releaseTag = release.checksumsUrl.match(/\/(test-\d+\.\d+\.\d+-\d+|v\d+(?:\.\d+)*)\/SHA256SUMS\.txt$/)?.[1];
  const tabs = [
    ...(directReady
      ? [
          {
            id: "ps",
            label: beta ? "PowerShell (Beta)" : "PowerShell",
            prompt: "PS>",
            cmd: `$f="$env:TEMP\\OpenSkydive-setup.exe"; curl.exe -fLo $f "${exeUrl}"; if ($?) { Get-FileHash $f${beta ? "" : "; Start-Process $f"} }`,
            note: beta
              ? "Unsigned preview. Compare the printed SHA-256 with the published checksum. Respect Windows warnings."
              : "Downloads the Windows x64 setup EXE, prints its SHA-256 hash, and launches the installer.",
          },
          ...(msi
            ? [
                {
                  id: "msi",
                  label: "MSI",
                  prompt: "PS>",
                  cmd: `$f="$env:TEMP\\OpenSkydive.msi"; curl.exe -fLo $f "${msiUrl}"; if ($?) { Get-FileHash $f${beta ? "" : "; msiexec /i $f"} }`,
                  note: beta ? "Downloads the unsigned MSI and prints its SHA-256 without launching it." : "Downloads the Windows Installer (.msi), prints its SHA-256 hash, and opens Windows Installer.",
                },
              ]
            : []),
        ]
      : []),
    {
      id: "source",
      label: "Build from source",
      prompt: "PS>",
      cmd: "git clone https://github.com/sumitttt4/openskydive.git; cd openskydive\\apps\\desktop; npm ci; npx tauri build",
      note: "Builds the native Windows x64 app locally. Requires Git, Node.js 22+, Rust, and Visual Studio C++ Build Tools.",
    },
    ...(directReady && releaseTag ? [{
      id: "gh",
      label: "GitHub CLI",
      prompt: "PS>",
      cmd: `gh release download ${releaseTag} --repo sumitttt4/openskydive -p "*-setup.exe" -p "*.msi" -p "SHA256SUMS.txt"`,
      note: "Downloads both Windows installers and their SHA-256 checksums for " + release.version + ". Requires GitHub CLI.",
    }] : []),
  ];

  const [tabId, setTabId] = useState<string>("");
  const [copied, setCopied] = useState(false);
  const timerRef = useRef<number | null>(null);
  const current = tabs.find((t) => t.id === tabId) ?? tabs[0];

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    };
  }, []);

  async function copyCommand() {
    let ok = false;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(current.cmd);
        ok = true;
      }
    } catch {
      ok = false;
    }
    if (!ok) {
      try {
        const el = document.createElement("textarea");
        el.value = current.cmd;
        el.setAttribute("readonly", "");
        el.style.position = "fixed";
        el.style.opacity = "0";
        document.body.appendChild(el);
        el.select();
        ok = document.execCommand("copy");
        document.body.removeChild(el);
      } catch {
        ok = false;
      }
    }
    setCopied(ok);
    if (ok) {
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
      timerRef.current = window.setTimeout(() => setCopied(false), 1800);
    }
  }

  if (compact) {
    return (
      <div className="cmdBar" aria-label="Install with command line">
        <span className="cmdPrompt" aria-hidden="true">{current.prompt}</span>
        <code title={current.cmd}>{current.cmd}</code>
        <button type="button" className="cmdCopy" onClick={copyCommand} aria-label="Copy install command">
          {copied ? <><Check size={13} aria-hidden="true" /> Copied</> : <><Copy size={13} aria-hidden="true" /> Copy</>}
        </button>
      </div>
    );
  }

  return (
    <div className="cmdBox" aria-label="Install via command line">
      <div className="cmdTop">
        <div className="cmdLeft">
          <span className="cmdIcon" aria-hidden="true"><Terminal size={14} /></span>
          <div className="cmdTabs" role="tablist" aria-label="Install command options">
            {tabs.map((t) => (
              <button
                key={t.id}
                type="button"
                role="tab"
                aria-selected={t.id === current.id}
                onClick={() => {
                  setTabId(t.id);
                  setCopied(false);
                }}
              >
                {t.label}
              </button>
            ))}
          </div>
        </div>
        <button type="button" className="cmdCopy" onClick={copyCommand} aria-label="Copy install command">
          {copied ? <><Check size={13} aria-hidden="true" /> Copied</> : <><Copy size={13} aria-hidden="true" /> Copy</>}
        </button>
      </div>
      <div role="tabpanel" className="cmdBody">
        <pre><code><span className="cmdPrompt">{current.prompt}</span> {current.cmd}</code></pre>
        <p className="cmdNote" role="status">{current.note}</p>
      </div>
    </div>
  );
}

function AndroidPanel({loaded,android}:Pick<ReleaseState,"loaded"|"android">){
  return <div className="releaseBox" id="android"><h2>Android</h2>
    <p>Tell your phone what to do. It looks at the screen, then taps and types for you, using the AI you choose.</p>
    <div className="links">
      {android
        ? <a className="primary" href={android.url} download={android.name}><Download size={17}/>Download for Android</a>
        : <span className="primary disabledBtn"><Download size={17}/>{loaded?"Not published yet":"Checking release…"}</span>}
    </div>
    {android&&<>
      <p>Version {android.version}, {formatSize(android.size)}. Needs Android 11 or later.</p>
      <p>Open the file and allow installs from your browser when Android asks. If an older test copy is installed, remove it first.</p>
      <p className="hashLine">SHA-256: {android.sha256}</p>
    </>}
  </div>
}

export function DownloadPanel(){
  const release=useRelease();
  const {beta,loaded,available,exe,msi,checksumsUrl,installer,releaseName,android,version}=release;
  const showDirect = loaded && available && !!exe;
  return <><div className="releaseBox"><small><i/>Windows · x64{showDirect && version && " · " + version}</small>
    {beta && <p><strong>Unsigned preview.</strong> For isolated testing only. Windows cannot verify the publisher. Respect any browser or Windows block.</p>}
    <div className="links">
      {showDirect ? (
        <a className="primary" href={exe?.url || installer} download={exe?.name || true}><Download size={17}/>{beta ? "Download unsigned preview (.exe)" : "Download for Windows (.exe)"}</a>
      ) : (
        <span className="primary disabledBtn"><Download size={17}/>{loaded ? "No public installer yet" : "Checking release…"}</span>
      )}
      {msi && <a className="secondaryBtn" href={msi.url} download={msi.name}><Download size={16}/>Windows Installer (.msi)</a>}
      {checksumsUrl && <a className="checksumLink" href={checksumsUrl} download="SHA256SUMS.txt">SHA-256 checksums</a>}
    </div>
    <CommandInstall release={release} />
    <a className="macLink" href="#macos">On a Mac? Help build the macOS version ↓</a>
    <p role="status">
      {releaseName
        ? `${releaseName} · ${beta ? "Unsigned · GitHub Releases" : "Direct download from openskydive.live"}`
        : !loaded
          ? "Windows 10/11 (x64) · Direct installer download"
          : "No public build could be confirmed. Try the interactive demo on the homepage or check back for the Windows beta."}
    </p>
  </div>
  <AndroidPanel loaded={loaded} android={android}/></>
}
