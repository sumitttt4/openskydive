import {
  Check,
  Cpu,
  Download,
  Globe2,
  Layers,
  Mic,
  Shield,
  Terminal,
  X,
} from "lucide-react";
import { InteractiveStageDemo } from "@/components/InteractiveStageDemo";
import { Reveal } from "@/components/Reveal";

const REPO_URL = "https://github.com/sumitttt4/openskydive";
const RELEASES_URL = `${REPO_URL}/releases/latest`;

const REGIONS = [
  {
    name: "Europe",
    status: "Live",
    note: "No EU waitlist. Run 100% locally with Ollama and Parakeet so screen frames and voice never leave your PC.",
  },
  {
    name: "India",
    status: "Live",
    note: "Built for everyday Windows laptops. Use OpenRouter, Gemini, or local GPU models with zero platform lock-in.",
  },
  {
    name: "Asia-Pacific",
    status: "Live",
    note: "Tokyo, Singapore, Seoul, Jakarta, Sydney. Connect to Gemini, Qwen-VL, Claude, or any OpenAI-compatible server.",
  },
  {
    name: "Americas & Everywhere",
    status: "Live",
    note: "No Mac requirement, no geo-fenced rollout, no closed beta invites. Download the Windows installer or clone the source.",
  },
];

const COMPARISON = [
  {
    capability: "Native Windows 10 / 11 app (single .exe installer)",
    openskydive: true,
    closedMac: false,
    openMac: false,
  },
  {
    capability: "Available in Europe, India, Asia & worldwide today",
    openskydive: true,
    closedMac: false,
    openMac: true,
  },
  {
    capability: "Works with any model (OpenRouter, Gemini, Claude, OpenAI, Ollama)",
    openskydive: true,
    closedMac: false,
    openMac: true,
  },
  {
    capability: "100% offline voice (Parakeet/Whisper) + local vision mode",
    openskydive: true,
    closedMac: false,
    openMac: true,
  },
  {
    capability: "Pure Rust + Tauri v2 (zero Python runtime needed)",
    openskydive: true,
    closedMac: true,
    openMac: false,
  },
  {
    capability: "Windows UI Automation grounding + Win32 Esc x2 killswitch",
    openskydive: true,
    closedMac: false,
    openMac: false,
  },
];

export default function HomePage() {
  return (
    <div className="min-h-screen bg-[#f5f6f8] text-[#101318]">
      {/* 1. Sky on top: transparent navbar + hero fading smoothly into #f5f6f8 cool paper */}
      <div className="hero-sky">
        <header className="sticky top-0 z-40 backdrop-blur-md bg-[#3d6fa8]/45 border-b border-white/15">
          <div className="mx-auto max-w-[1060px] px-6 h-16 flex items-center justify-between gap-4">
            <a
              href="#"
              className="flex items-center gap-2.5 shrink-0 whitespace-nowrap text-white"
            >
              <span className="h-7 w-7 rounded-[9px] bg-white/18 border border-white/30 backdrop-blur-sm flex items-center justify-center font-editorial text-[16px] leading-none">
                O
              </span>
              <span className="font-editorial text-[21px] tracking-[-0.02em] leading-none">
                OpenSkydive
              </span>
            </a>

            <nav className="hidden md:flex items-center gap-6 text-[13.5px] text-white/85 whitespace-nowrap">
              <a href="#features" className="hover:text-white transition-colors">
                Features
              </a>
              <a href="#everywhere" className="hover:text-white transition-colors">
                Everywhere
              </a>
              <a href="#compare" className="hover:text-white transition-colors">
                Compare
              </a>
              <a href="#install" className="hover:text-white transition-colors">
                Install
              </a>
            </nav>

            <div className="flex items-center gap-2 shrink-0 whitespace-nowrap">
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="rounded-xl bg-white/15 hover:bg-white/25 border border-white/25 px-3.5 py-2 text-[13px] font-medium text-white backdrop-blur-sm transition-colors"
              >
                GitHub
              </a>
              <a
                href={RELEASES_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1.5 rounded-xl bg-white hover:bg-white/92 px-3.5 py-2 text-[13px] font-medium text-[#101318] shadow-sm transition-all active:scale-[0.98]"
              >
                <Download className="h-3.5 w-3.5 shrink-0" />
                Download
              </a>
            </div>
          </div>
        </header>

        {/* Hero */}
        <section className="mx-auto max-w-[1060px] px-6 pt-10 sm:pt-14 pb-12">
          <div className="max-w-[840px] mx-auto text-center">
            <div className="inline-flex items-center gap-2 rounded-full bg-white/18 border border-white/30 backdrop-blur-md px-3.5 py-1.5 text-[12.5px] font-medium text-white mb-5 shadow-xs">
              <span className="h-2 w-2 rounded-full bg-[#ffd3b8]" />
              Open source on Windows 10 &amp; 11 · Europe, India, Asia &amp; everywhere
            </div>

            <h1 className="font-editorial hero-text-shadow text-[44px] sm:text-[62px] leading-[1.06] text-white">
              Talk to your Windows PC.
              <br />
              Watch any model{" "}
              <span className="sunrise-text italic pb-1 inline-block">
                drive it live.
              </span>
            </h1>

            <p className="mt-4 text-[15.5px] sm:text-[16.5px] leading-[1.6] text-white/92 hero-text-shadow max-w-[540px] mx-auto">
              The open-source, Windows-native voice and screen agent. Bring OpenRouter,
              Gemini, Claude, OpenAI, or local Ollama with zero Mac tax and zero waitlist.
            </p>

            <div className="mt-7 flex flex-wrap items-center justify-center gap-3">
              <a
                href={RELEASES_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl bg-white hover:bg-white/94 px-5 py-3 text-[14.5px] font-medium text-[#101318] shadow-[0_10px_30px_-10px_rgba(16,22,34,0.35)] transition-all active:scale-[0.98]"
              >
                <Download className="h-4 w-4 shrink-0" />
                Download for Windows (.exe)
              </a>
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl bg-white/16 hover:bg-white/24 border border-white/30 backdrop-blur-md px-5 py-3 text-[14.5px] font-medium text-white transition-all active:scale-[0.98]"
              >
                <Terminal className="h-4 w-4 shrink-0" />
                View Rust source
              </a>
            </div>
          </div>

          {/* Interactive Daylight Windows Desktop + True-Dark Notch */}
          <div className="mt-9">
            <InteractiveStageDemo />
          </div>
        </section>
      </div>

      {/* 2. Four Pastel-Framed Feature Cards (Peach, Mint, Sky, Sand + floating white pebbles) */}
      <section id="features" className="mx-auto max-w-[1060px] px-6 py-20">
        <Reveal>
          <div className="max-w-[620px]">
            <span className="kicker-pill mb-4">
              <span className="h-1.5 w-1.5 rounded-full bg-[#d97757]" />
              Built natively for Windows
            </span>
            <h2 className="font-editorial text-[38px] sm:text-[48px] leading-[1.08] text-[#101318]">
              Calm on your desk. Fast under the hood.
            </h2>
            <p className="mt-3 text-[15.5px] text-[#4f5661] max-w-[520px]">
              One Rust binary with Windows UI Automation grounding, offline voice recognition,
              and a deterministic safety gate before every click.
            </p>
          </div>
        </Reveal>

        <div className="mt-10 grid grid-cols-1 md:grid-cols-2 gap-6">
          {/* Card 1: PEACH - Available Everywhere */}
          <Reveal>
            <article className="wb-card wb-card-interactive p-5 flex flex-col h-full">
              <div className="pastel-peach rounded-[16px] p-5 min-h-[200px] flex flex-col justify-center gap-2.5">
                <div className="grid grid-cols-2 gap-2.5">
                  {[
                    ["Europe", "Local / EU ready"],
                    ["India", "Zero USD lock-in"],
                    ["Asia-Pacific", "Low-latency BYOK"],
                    ["Offline PC", "Ollama + Parakeet"],
                  ].map(([region, sub]) => (
                    <div key={region} className="pebble px-3 py-2.5">
                      <div className="flex items-center justify-between">
                        <span className="text-[12.5px] font-medium text-[#101318]">
                          {region}
                        </span>
                        <span className="h-2 w-2 rounded-full bg-[#1f9d48]" />
                      </div>
                      <div className="text-[11px] text-[#7c828c] mt-0.5">{sub}</div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="pt-5 px-1 flex-1 flex flex-col">
                <div
                  className="h-9 w-9 rounded-xl flex items-center justify-center mb-3.5"
                  style={{
                    backgroundColor: "rgba(217, 119, 87, 0.14)",
                    border: "1px solid rgba(217, 119, 87, 0.30)",
                    color: "#b4532f",
                  }}
                >
                  <Globe2 className="h-4 w-4" />
                </div>
                <h3 className="font-editorial text-[26px] leading-[1.15] text-[#101318]">
                  Available everywhere, because it is open source
                </h3>
                <p className="mt-2 text-[14.5px] text-[#4f5661]">
                  No US-only beta and no macOS requirement. Run OpenSkydive today across
                  Europe, India, Asia, and air-gapped Windows workstations.
                </p>
              </div>
            </article>
          </Reveal>

          {/* Card 2: MINT - Any Model */}
          <Reveal delayMs={80}>
            <article className="wb-card wb-card-interactive p-5 flex flex-col h-full">
              <div className="pastel-mint rounded-[16px] p-5 min-h-[200px] flex flex-col justify-center gap-2">
                {[
                  ["openrouter:google/gemini-2.5-flash", "200+ models"],
                  ["anthropic:claude-sonnet-4-20250514", "Direct SSE"],
                  ["ollama:qwen2.5vl:7b", "100% local GPU"],
                ].map(([spec, badge]) => (
                  <div
                    key={spec}
                    className="pebble px-3.5 py-2.5 flex items-center justify-between gap-2"
                  >
                    <code className="font-mono text-[11.5px] text-[#101318] truncate">
                      {spec}
                    </code>
                    <span className="shrink-0 rounded-md bg-[#eceef2] px-2 py-0.5 text-[10.5px] font-medium text-[#4f5661]">
                      {badge}
                    </span>
                  </div>
                ))}
              </div>

              <div className="pt-5 px-1 flex-1 flex flex-col">
                <div
                  className="h-9 w-9 rounded-xl flex items-center justify-center mb-3.5"
                  style={{
                    backgroundColor: "rgba(31, 157, 72, 0.14)",
                    border: "1px solid rgba(31, 157, 72, 0.30)",
                    color: "#1f9d48",
                  }}
                >
                  <Cpu className="h-4 w-4" />
                </div>
                <h3 className="font-editorial text-[26px] leading-[1.15] text-[#101318]">
                  Swap any vision model with one string
                </h3>
                <p className="mt-2 text-[14.5px] text-[#4f5661]">
                  Thin streaming HTTP adapters with zero vendor SDK bloat. Switch between
                  OpenRouter, Gemini, Claude, OpenAI, Ollama, LM Studio, or offline Demo mode.
                </p>
              </div>
            </article>
          </Reveal>

          {/* Card 3: SKY - Native Windows UIA & Offline Voice */}
          <Reveal>
            <article className="wb-card wb-card-interactive p-5 flex flex-col h-full">
              <div className="pastel-sky rounded-[16px] p-5 min-h-[200px] flex flex-col justify-center gap-2.5">
                <div className="pebble px-3.5 py-3">
                  <div className="flex items-center justify-between text-[11px] text-[#7c828c] font-mono">
                    <span>IUIAutomation + DPI v2</span>
                    <span className="text-[#1f9d48]">14ms</span>
                  </div>
                  <div className="mt-2 flex flex-wrap gap-1.5 font-mono text-[11px]">
                    <span className="rounded-md bg-[#eceef2] px-2 py-1 text-[#101318]">
                      [Edit &quot;Search&quot; @(412, 88)]
                    </span>
                    <span className="rounded-md bg-[#eceef2] px-2 py-1 text-[#101318]">
                      [Button &quot;New Tab&quot; @(760, 44)]
                    </span>
                  </div>
                </div>
                <div className="pebble px-3.5 py-2.5 flex items-center justify-between text-[12px]">
                  <span className="inline-flex items-center gap-2 text-[#101318] font-medium">
                    <Mic className="h-3.5 w-3.5 text-[#3d6fa8]" />
                    WASAPI + Parakeet TDT v3
                  </span>
                  <span className="font-mono text-[11px] text-[#7c828c]">Alt + Space</span>
                </div>
              </div>

              <div className="pt-5 px-1 flex-1 flex flex-col">
                <div
                  className="h-9 w-9 rounded-xl flex items-center justify-center mb-3.5"
                  style={{
                    backgroundColor: "rgba(61, 111, 168, 0.14)",
                    border: "1px solid rgba(61, 111, 168, 0.30)",
                    color: "#3d6fa8",
                  }}
                >
                  <Layers className="h-4 w-4" />
                </div>
                <h3 className="font-editorial text-[26px] leading-[1.15] text-[#101318]">
                  Grounded in real Windows controls &amp; local voice
                </h3>
                <p className="mt-2 text-[14.5px] text-[#4f5661]">
                  Every frame pairs with Windows UI Automation coordinates while redacting
                  password fields and excluding OpenSkydive&apos;s own overlays from capture.
                </p>
              </div>
            </article>
          </Reveal>

          {/* Card 4: SAND - Safety Gate & Killswitch */}
          <Reveal delayMs={80}>
            <article className="wb-card wb-card-interactive p-5 flex flex-col h-full">
              <div className="pastel-sand rounded-[16px] p-5 min-h-[200px] flex flex-col justify-center gap-2.5">
                <div className="pebble px-3.5 py-3 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="text-[11px] font-medium text-[#c62828]">
                      Blocked by Windows Safety Gate
                    </div>
                    <code className="font-mono text-[11px] text-[#4f5661] block truncate mt-0.5">
                      Remove-Item -Recurse -Force
                    </code>
                  </div>
                  <span className="shrink-0 rounded-md bg-[#fef2f2] border border-[#fecaca] px-2 py-0.5 font-mono text-[10.5px] text-[#c62828]">
                    DENY
                  </span>
                </div>
                <div className="pebble px-3.5 py-2.5 flex items-center justify-between text-[12px]">
                  <span className="text-[#101318] font-medium">
                    Global Win32 Killswitch
                  </span>
                  <kbd className="rounded-md bg-[#eceef2] border border-[#101622]/12 px-2 py-0.5 font-mono text-[11px] text-[#101318]">
                    Esc x2
                  </kbd>
                </div>
              </div>

              <div className="pt-5 px-1 flex-1 flex flex-col">
                <div
                  className="h-9 w-9 rounded-xl flex items-center justify-center mb-3.5"
                  style={{
                    backgroundColor: "rgba(180, 125, 38, 0.14)",
                    border: "1px solid rgba(180, 125, 38, 0.30)",
                    color: "#9a6518",
                  }}
                >
                  <Shield className="h-4 w-4" />
                </div>
                <h3 className="font-editorial text-[26px] leading-[1.15] text-[#101318]">
                  Dry-Run by default, instant halt on double-Esc
                </h3>
                <p className="mt-2 text-[14.5px] text-[#4f5661]">
                  Preview plans on your real desktop before granting Drive access. Touch your
                  mouse or keyboard anytime to auto-pause via Win32 low-level hooks.
                </p>
              </div>
            </article>
          </Reveal>
        </div>
      </section>

      {/* 3. Global Availability Section (Europe, India, Asia, Everywhere) */}
      <section id="everywhere" className="mx-auto max-w-[1060px] px-6 py-16">
        <Reveal>
          <div className="wb-card p-7 sm:p-10">
            <div className="max-w-[600px]">
              <span className="kicker-pill mb-4">
                <span className="h-1.5 w-1.5 rounded-full bg-[#1f9d48]" />
                Zero geo-blocking
              </span>
              <h2 className="font-editorial text-[36px] sm:text-[46px] leading-[1.08] text-[#101318]">
                Ready in Europe, India, Asia, and everywhere else today.
              </h2>
              <p className="mt-3 text-[15px] text-[#4f5661]">
                Closed desktop agents roll out to US Mac users first and leave everyone else
                on a waitlist. OpenSkydive is Apache 2.0 and runs directly on Windows with
                whatever model you choose.
              </p>
            </div>

            <div className="mt-8 grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
              {REGIONS.map((r) => (
                <div
                  key={r.name}
                  className="rounded-2xl bg-[#f5f6f8] border border-[#101622]/[0.08] p-4 flex flex-col justify-between"
                >
                  <div>
                    <div className="flex items-center justify-between gap-2">
                      <h3 className="font-editorial text-[21px] text-[#101318] leading-tight">
                        {r.name}
                      </h3>
                      <span className="inline-flex items-center gap-1 rounded-full bg-[#1f9d48]/12 px-2 py-0.5 text-[11px] font-medium text-[#1f9d48] shrink-0 whitespace-nowrap">
                        <span className="h-1.5 w-1.5 rounded-full bg-[#1f9d48]" />
                        {r.status}
                      </span>
                    </div>
                    <p className="mt-2.5 text-[13.5px] leading-[1.55] text-[#4f5661]">
                      {r.note}
                    </p>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </Reveal>
      </section>

      {/* 4. Honest Comparison Table */}
      <section id="compare" className="mx-auto max-w-[1060px] px-6 py-16">
        <Reveal>
          <div className="max-w-[560px] mb-8">
            <h2 className="font-editorial text-[36px] sm:text-[44px] leading-[1.08] text-[#101318]">
              How OpenSkydive compares
            </h2>
            <p className="mt-2.5 text-[15px] text-[#4f5661]">
              Designed from scratch for Windows desktops instead of wrapping a macOS-only flow.
            </p>
          </div>

          <div className="wb-card overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="border-b border-[#101622]/[0.09] bg-[#f5f6f8]/70 text-[13px] font-medium text-[#4f5661]">
                    <th className="py-3.5 px-5">Capability</th>
                    <th className="py-3.5 px-5 text-[#101318] font-semibold">OpenSkydive</th>
                    <th className="py-3.5 px-5">Closed macOS Agents</th>
                    <th className="py-3.5 px-5">macOS OSS Agents</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[#101622]/[0.07] text-[14px]">
                  {COMPARISON.map((row) => (
                    <tr key={row.capability} className="hover:bg-[#f5f6f8]/50 transition-colors">
                      <td className="py-3.5 px-5 text-[#101318] font-medium">
                        {row.capability}
                      </td>
                      <td className="py-3.5 px-5">
                        <span className="inline-flex items-center gap-1.5 text-[#1f9d48] font-medium">
                          <Check className="h-4 w-4" />
                          Yes
                        </span>
                      </td>
                      <td className="py-3.5 px-5 text-[#7c828c]">
                        {row.closedMac ? (
                          <Check className="h-4 w-4 text-[#4f5661]" />
                        ) : (
                          <X className="h-4 w-4 text-[#7c828c]" />
                        )}
                      </td>
                      <td className="py-3.5 px-5 text-[#7c828c]">
                        {row.openMac ? (
                          <Check className="h-4 w-4 text-[#4f5661]" />
                        ) : (
                          <X className="h-4 w-4 text-[#7c828c]" />
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </Reveal>
      </section>

      {/* 5. Closing Light-Mode Install CTA (Near-black primary button for strongest contrast) */}
      <section id="install" className="mx-auto max-w-[1060px] px-6 pt-12 pb-20">
        <Reveal>
          <div className="wb-card p-8 sm:p-11 grid grid-cols-1 lg:grid-cols-12 gap-8 items-center">
            <div className="lg:col-span-7">
              <span className="kicker-pill mb-4">Apache 2.0 · Single Windows installer</span>
              <h2 className="font-editorial text-[36px] sm:text-[46px] leading-[1.08] text-[#101318]">
                Try Dry-Run on your Windows PC in sixty seconds.
              </h2>
              <p className="mt-3 text-[15px] text-[#4f5661] max-w-[480px]">
                No account, no subscription, and works offline right away with Demo mode or
                Ollama. Upgrade to live Drive mode whenever you are ready.
              </p>
              <div className="mt-7 flex flex-wrap gap-3">
                <a
                  href={RELEASES_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-2 rounded-xl bg-[#101318] hover:bg-[#1e232c] text-white px-5 py-3 text-[14px] font-medium shadow-sm transition-all active:scale-[0.98]"
                >
                  <Download className="h-4 w-4 shrink-0" />
                  Download OpenSkydive (.exe)
                </a>
                <a
                  href={REPO_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-2 rounded-xl bg-[#eceef2] hover:bg-[#e3e6eb] text-[#101318] px-5 py-3 text-[14px] font-medium transition-colors"
                >
                  Star on GitHub
                </a>
              </div>
            </div>

            <div className="lg:col-span-5 pastel-peach rounded-2xl p-4">
              <div className="pebble p-4 font-mono text-[12px] text-[#101318] space-y-1.5 overflow-x-auto">
                <div className="text-[#7c828c]"># Build from source on Windows</div>
                <div>git clone {REPO_URL}.git</div>
                <div>cd openskydive/apps/desktop</div>
                <div>npm install</div>
                <div>npm run tauri dev</div>
              </div>
            </div>
          </div>
        </Reveal>
      </section>

      {/* Footer */}
      <footer className="border-t border-[#101622]/[0.09] py-8">
        <div className="mx-auto max-w-[1060px] px-6 flex flex-wrap items-center justify-between gap-4 text-[13px] text-[#7c828c]">
          <div className="flex items-center gap-2">
            <span className="font-editorial text-[17px] text-[#101318]">OpenSkydive</span>
            <span>·</span>
            <span>Windows 10 &amp; 11 · Apache 2.0</span>
          </div>
          <div className="flex items-center gap-5">
            <a href={REPO_URL} target="_blank" rel="noreferrer" className="hover:text-[#101318]">
              GitHub
            </a>
            <a href={RELEASES_URL} target="_blank" rel="noreferrer" className="hover:text-[#101318]">
              Windows Releases
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
