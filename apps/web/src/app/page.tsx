import {
  Check,
  Cpu,
  Download,
  Globe2,
  KeyRound,
  Lock,
  Mic,
  Monitor,
  Shield,
  Terminal,
  X,
} from "lucide-react";
import { InteractiveStageDemo } from "@/components/InteractiveStageDemo";

const REPO_URL = "https://github.com/sumitttt4/openskydive";
const RELEASES_URL = `${REPO_URL}/releases/latest`;

const REGIONS = [
  {
    name: "Europe",
    detail: "No EU AI waitlist. Run 100% local with Ollama + Parakeet so zero screen frames or voice audio ever leave your Windows PC.",
    tag: "Available now",
  },
  {
    name: "India",
    detail: "Works on everyday Windows laptops from day one. Bring an OpenRouter, Gemini, or local key with zero $200/mo platform lock-in.",
    tag: "Available now",
  },
  {
    name: "Asia-Pacific",
    detail: "Tokyo, Singapore, Seoul, Jakarta, Sydney. Point OpenSkydive at Gemini, Qwen-VL, Claude, or your own regional inference endpoint.",
    tag: "Available now",
  },
  {
    name: "Americas, Africa & Middle East",
    detail: "No regional feature flags, no Mac requirement, no closed beta invite codes. Clone the repo or download the Windows installer.",
    tag: "Available now",
  },
];

const MODEL_STRINGS = [
  {
    vendor: "OpenRouter",
    spec: "openrouter:google/gemini-2.5-flash",
    note: "One key for 200+ vision models",
  },
  {
    vendor: "Google Gemini",
    spec: "gemini:gemini-2.5-flash",
    note: "Direct SSE streaming + 0..1000 grid",
  },
  {
    vendor: "Anthropic Claude",
    spec: "anthropic:claude-sonnet-4-20250514",
    note: "Direct Messages API streaming",
  },
  {
    vendor: "OpenAI",
    spec: "openai:gpt-4o",
    note: "Direct Chat Completions vision",
  },
  {
    vendor: "Ollama / LM Studio",
    spec: "ollama:qwen2.5vl:7b",
    note: "100% offline on your Windows GPU",
  },
  {
    vendor: "Offline Demo",
    spec: "demo:scripted",
    note: "Try real UIA + Stage overlay with no key",
  },
];

const COMPARISON = [
  {
    feature: "Native Windows 10 / 11 desktop app",
    openskydive: true,
    closedMac: false,
    openMac: false,
  },
  {
    feature: "Available in Europe, India, Asia & worldwide",
    openskydive: true,
    closedMac: false,
    openMac: true,
  },
  {
    feature: "Use any model (Gemini, Claude, OpenAI, OpenRouter, Ollama)",
    openskydive: true,
    closedMac: false,
    openMac: true,
  },
  {
    feature: "100% offline voice + local vision mode (zero cloud)",
    openskydive: true,
    closedMac: false,
    openMac: true,
  },
  {
    feature: "Single .exe installer (Pure Rust, zero Python required)",
    openskydive: true,
    closedMac: true,
    openMac: false,
  },
  {
    feature: "Windows UI Automation grounding + Win32 Esc x2 killswitch",
    openskydive: true,
    closedMac: false,
    openMac: false,
  },
];

export default function HomePage() {
  return (
    <div className="min-h-screen bg-[#F6F8FB] text-[#0A1628]">
      {/* Navigation */}
      <header className="sticky top-0 z-30 border-b border-[#DCE4F0] bg-[#F6F8FB]/90 backdrop-blur-md">
        <div className="mx-auto max-w-6xl px-6 h-16 flex items-center justify-between">
          <a href="#" className="flex items-center gap-2.5 shrink-0 whitespace-nowrap">
            <span className="h-7 w-7 rounded-lg bg-[#0264E0] text-white flex items-center justify-center font-display font-bold text-[14px]">
              OS
            </span>
            <span className="font-display text-[17px] font-semibold tracking-tight">
              OpenSkydive
            </span>
          </a>

          <nav className="hidden lg:flex items-center gap-7 text-[14px] text-[#42546D] whitespace-nowrap">
            <a href="#everywhere" className="hover:text-[#0A1628] transition-colors">
              Available everywhere
            </a>
            <a href="#models" className="hover:text-[#0A1628] transition-colors">
              Any model
            </a>
            <a href="#windows" className="hover:text-[#0A1628] transition-colors">
              Windows architecture
            </a>
            <a href="#compare" className="hover:text-[#0A1628] transition-colors">
              Compare
            </a>
          </nav>

          <div className="flex items-center gap-2.5 shrink-0 whitespace-nowrap">
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              className="rounded-lg border border-[#C2CFE2] bg-white hover:bg-[#EDF3FC] px-3.5 py-2 text-[13px] font-medium text-[#0A1628] transition-colors"
            >
              GitHub
            </a>
            <a
              href={RELEASES_URL}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 rounded-lg bg-[#0264E0] hover:bg-[#004EB3] px-3.5 py-2 text-[13px] font-semibold text-white transition-colors"
            >
              <Download className="h-3.5 w-3.5 shrink-0" />
              Download for Windows
            </a>
          </div>
        </div>
      </header>

      {/* Hero Section */}
      <section className="sky-horizon border-b border-[#DCE4F0]">
        <div className="mx-auto max-w-6xl px-6 pt-14 pb-20">
          <div className="max-w-4xl">
            <div className="inline-flex items-center gap-2 rounded-full border border-[#C2CFE2] bg-white px-3.5 py-1.5 text-[12px] font-medium text-[#0A1628] mb-6">
              <span className="h-2 w-2 rounded-full bg-emerald-500 shrink-0" />
              Open source (Apache 2.0) for Windows 10 & 11 - Live in Europe, India, Asia, and everywhere
            </div>

            <h1 className="font-display text-[40px] sm:text-[52px] font-bold tracking-[-0.03em] leading-[1.08] text-[#0A1628] max-w-3xl">
              Talk to your Windows PC. Watch any model drive it live.
            </h1>

            <p className="mt-5 text-[18px] leading-[1.6] text-[#42546D] max-w-2xl">
              OpenSkydive is the open-source, Windows-native alternative to closed macOS screen agents.
              Stream your screen and Windows UI Automation tree to OpenRouter, Gemini, Claude, OpenAI,
              or a local Ollama model with zero waitlist and zero Python setup.
            </p>

            <div className="mt-8 flex flex-wrap items-center gap-3">
              <a
                href={RELEASES_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl bg-[#0264E0] hover:bg-[#004EB3] px-5 py-3 text-[15px] font-semibold text-white shadow-sm transition-colors"
              >
                <Download className="h-4 w-4" />
                Download Windows Installer (.exe)
              </a>
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl border border-[#C2CFE2] bg-white hover:bg-[#F0F5FC] px-5 py-3 text-[15px] font-medium text-[#0A1628] transition-colors"
              >
                <Terminal className="h-4 w-4 text-[#42546D]" />
                Read the Rust source
              </a>
            </div>
          </div>

          {/* Interactive Windows Desktop Stage Demo */}
          <div className="mt-12">
            <InteractiveStageDemo />
          </div>
        </div>
      </section>

      {/* Available Everywhere Section */}
      <section id="everywhere" className="mx-auto max-w-6xl px-6 py-20 border-b border-[#DCE4F0]">
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-10 items-start">
          <div className="lg:col-span-5">
            <div className="inline-flex items-center gap-2 text-[13px] font-medium text-[#0264E0] mb-3">
              <Globe2 className="h-4 w-4" />
              Zero geo-fencing. Zero macOS tax.
            </div>
            <h2 className="font-display text-[32px] sm:text-[38px] font-bold tracking-[-0.025em] leading-[1.12]">
              Available in Europe, India, Asia, and everywhere else today.
            </h2>
            <p className="mt-4 text-[16px] leading-[1.65] text-[#42546D]">
              Most desktop AI launches ship on macOS first and gate regions behind US-only rollouts.
              Because OpenSkydive is open source and runs natively on Windows with your own API key or
              local GPU, nobody can lock your country or operating system out.
            </p>
            <div className="mt-6 rounded-xl border border-[#DCE4F0] bg-white p-4 font-mono text-[12px] text-[#0A1628]">
              <div className="text-[#64748B] mb-1"># Check availability in your region</div>
              <div>status: OPEN_SOURCE_EVERYWHERE</div>
              <div>platforms: Windows 10, Windows 11 (x64)</div>
              <div>waitlist: 0 days</div>
            </div>
          </div>

          <div className="lg:col-span-7 grid grid-cols-1 sm:grid-cols-2 gap-4">
            {REGIONS.map((region) => (
              <div
                key={region.name}
                className="rounded-2xl border border-[#DCE4F0] bg-white p-5 flex flex-col justify-between"
              >
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <h3 className="font-display text-[19px] font-semibold text-[#0A1628] leading-snug">
                      {region.name}
                    </h3>
                    <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-50 border border-emerald-200 px-2.5 py-0.5 text-[11px] font-medium text-emerald-800 shrink-0 whitespace-nowrap">
                      <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                      {region.tag}
                    </span>
                  </div>
                  <p className="mt-2.5 text-[14px] leading-[1.6] text-[#42546D]">
                    {region.detail}
                  </p>
                </div>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Any Model Section */}
      <section id="models" className="mx-auto max-w-6xl px-6 py-20 border-b border-[#DCE4F0]">
        <div className="max-w-2xl">
          <h2 className="font-display text-[32px] sm:text-[38px] font-bold tracking-[-0.025em] leading-[1.12]">
            One string picks any cloud or local model.
          </h2>
          <p className="mt-3 text-[16px] leading-[1.6] text-[#42546D]">
            No proprietary vendor SDKs. OpenSkydive talks directly over streaming HTTP SSE so you can
            switch models whenever a faster or cheaper vision model drops.
          </p>
        </div>

        <div className="mt-8 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3.5">
          {MODEL_STRINGS.map((m) => (
            <div
              key={m.spec}
              className="rounded-xl border border-[#DCE4F0] bg-white p-4 flex flex-col justify-between"
            >
              <div className="flex items-center justify-between">
                <span className="text-[14px] font-semibold text-[#0A1628]">{m.vendor}</span>
                <KeyRound className="h-3.5 w-3.5 text-[#64748B]" />
              </div>
              <code className="mt-2.5 block rounded-lg bg-[#F1F5FA] px-2.5 py-2 font-mono text-[12px] text-[#0264E0] break-all">
                {m.spec}
              </code>
              <p className="mt-2.5 text-[12px] text-[#42546D]">{m.note}</p>
            </div>
          ))}
        </div>
      </section>

      {/* Windows Native Engineering Section */}
      <section id="windows" className="mx-auto max-w-6xl px-6 py-20 border-b border-[#DCE4F0]">
        <div className="max-w-2xl">
          <h2 className="font-display text-[32px] sm:text-[38px] font-bold tracking-[-0.025em] leading-[1.12]">
            Engineered natively for Windows, not ported as an afterthought.
          </h2>
          <p className="mt-3 text-[16px] leading-[1.6] text-[#42546D]">
            Built in pure Rust and Tauri v2 so the entire desktop runtime ships as one fast installer.
          </p>
        </div>

        <div className="mt-10 grid grid-cols-1 md:grid-cols-2 gap-6">
          <div className="flex gap-4">
            <div className="h-10 w-10 rounded-xl bg-[#E7F1FF] text-[#0264E0] flex items-center justify-center shrink-0">
              <Monitor className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-[16px] font-semibold text-[#0A1628]">
                Multi-monitor DPI v2 & capture-excluded overlays
              </h3>
              <p className="mt-1.5 text-[14px] leading-[1.6] text-[#42546D]">
                Coordinates map cleanly across mixed-scaling monitors via Win32 VIRTUALDESK, while
                WDA_EXCLUDEFROMCAPTURE keeps OpenSkydive&apos;s own pointer and HUD completely invisible
                to the AI&apos;s screenshots.
              </p>
            </div>
          </div>

          <div className="flex gap-4">
            <div className="h-10 w-10 rounded-xl bg-[#E7F1FF] text-[#0264E0] flex items-center justify-center shrink-0">
              <Cpu className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-[16px] font-semibold text-[#0A1628]">
                Windows UI Automation grounding
              </h3>
              <p className="mt-1.5 text-[14px] leading-[1.6] text-[#42546D]">
                Every frame is paired with a compact IUIAutomation control tree so even small local
                models click exact buttons and inputs. Password fields are automatically redacted and
                Administrator (UIPI) windows are detected upfront.
              </p>
            </div>
          </div>

          <div className="flex gap-4">
            <div className="h-10 w-10 rounded-xl bg-[#E7F1FF] text-[#0264E0] flex items-center justify-center shrink-0">
              <Shield className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-[16px] font-semibold text-[#0A1628]">
                Dry-Run by default, PowerShell guardrails & Esc x2 killswitch
              </h3>
              <p className="mt-1.5 text-[14px] leading-[1.6] text-[#42546D]">
                Dry-Run previews every move on the live Stage overlay before you enable Drive mode.
                A dedicated Win32 WH_KEYBOARD_LL / WH_MOUSE_LL hook thread halts on double-Esc and
                pauses the instant you move your physical mouse.
              </p>
            </div>
          </div>

          <div className="flex gap-4">
            <div className="h-10 w-10 rounded-xl bg-[#E7F1FF] text-[#0264E0] flex items-center justify-center shrink-0">
              <Mic className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-[16px] font-semibold text-[#0A1628]">
                Built-in offline WASAPI voice recognition
              </h3>
              <p className="mt-1.5 text-[14px] leading-[1.6] text-[#42546D]">
                Hold Alt + Space anywhere on Windows and speak naturally. Bundled Parakeet TDT v3 and
                Whisper Large v3 Turbo transcribe locally on your PC and dispatch commands directly to
                OpenSkydive.
              </p>
            </div>
          </div>
        </div>
      </section>

      {/* Comparison Table */}
      <section id="compare" className="mx-auto max-w-6xl px-6 py-20 border-b border-[#DCE4F0]">
        <div className="max-w-2xl mb-8">
          <h2 className="font-display text-[32px] sm:text-[38px] font-bold tracking-[-0.025em] leading-[1.12]">
            How OpenSkydive compares
          </h2>
        </div>

        <div className="overflow-x-auto rounded-2xl border border-[#DCE4F0] bg-white">
          <table className="w-full text-left border-collapse">
            <thead>
              <tr className="border-b border-[#DCE4F0] bg-[#F8FAFD] text-[13px] font-semibold text-[#0A1628]">
                <th className="py-3.5 px-5">Capability</th>
                <th className="py-3.5 px-5 text-[#0264E0]">OpenSkydive</th>
                <th className="py-3.5 px-5 text-[#64748B]">Closed macOS Agents</th>
                <th className="py-3.5 px-5 text-[#64748B]">macOS-only OSS Agents</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#DCE4F0] text-[14px]">
              {COMPARISON.map((row) => (
                <tr key={row.feature}>
                  <td className="py-3.5 px-5 font-medium text-[#0A1628]">{row.feature}</td>
                  <td className="py-3.5 px-5">
                    {row.openskydive ? (
                      <span className="inline-flex items-center gap-1.5 text-emerald-700 font-medium">
                        <Check className="h-4 w-4" /> Yes
                      </span>
                    ) : (
                      <X className="h-4 w-4 text-slate-400" />
                    )}
                  </td>
                  <td className="py-3.5 px-5 text-[#64748B]">
                    {row.closedMac ? (
                      <Check className="h-4 w-4 text-slate-600" />
                    ) : (
                      <X className="h-4 w-4 text-slate-500" />
                    )}
                  </td>
                  <td className="py-3.5 px-5 text-[#64748B]">
                    {row.openMac ? (
                      <Check className="h-4 w-4 text-slate-600" />
                    ) : (
                      <X className="h-4 w-4 text-slate-500" />
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* Final CTA + Build From Source */}
      <section className="mx-auto max-w-6xl px-6 py-20">
        <div className="rounded-3xl bg-[#0A1628] text-white p-8 sm:p-12 grid grid-cols-1 lg:grid-cols-12 gap-8 items-center">
          <div className="lg:col-span-7">
            <div className="inline-flex items-center gap-2 text-[13px] text-sky-300 font-medium mb-3">
              <Lock className="h-4 w-4" />
              Apache 2.0 Open Source
            </div>
            <h2 className="font-display text-[32px] sm:text-[40px] font-bold tracking-[-0.025em] leading-[1.1]">
              Ready on Windows everywhere. Try Dry-Run in 60 seconds.
            </h2>
            <p className="mt-3 text-[15px] leading-[1.6] text-slate-300 max-w-xl">
              Download the native Windows installer or build straight from the repository. No account,
              no waitlist, and works offline out of the box with Demo mode or Ollama.
            </p>
            <div className="mt-7 flex flex-wrap gap-3">
              <a
                href={RELEASES_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl bg-[#38BDF8] hover:bg-[#7DD3FC] text-[#0A1628] px-5 py-3 text-[14px] font-semibold transition-colors"
              >
                <Download className="h-4 w-4" />
                Download OpenSkydive (.exe)
              </a>
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-2 rounded-xl border border-white/20 hover:bg-white/10 px-5 py-3 text-[14px] font-medium text-white transition-colors"
              >
                Star on GitHub
              </a>
            </div>
          </div>

          <div className="lg:col-span-5 rounded-2xl bg-[#11223D] border border-white/10 p-5 font-mono text-[12px] text-sky-100 space-y-2 overflow-x-auto">
            <div className="text-slate-400"># Build from source on Windows</div>
            <div>git clone {REPO_URL}.git</div>
            <div>cd openskydive/apps/desktop</div>
            <div>npm install</div>
            <div>npm run tauri dev</div>
          </div>
        </div>
      </section>

      {/* Footer */}
      <footer className="border-t border-[#DCE4F0] py-8">
        <div className="mx-auto max-w-6xl px-6 flex flex-wrap items-center justify-between gap-4 text-[13px] text-[#64748B]">
          <div>OpenSkydive for Windows - Apache 2.0 License</div>
          <div className="flex items-center gap-5">
            <a href={REPO_URL} target="_blank" rel="noreferrer" className="hover:text-[#0A1628]">
              GitHub
            </a>
            <a href={RELEASES_URL} target="_blank" rel="noreferrer" className="hover:text-[#0A1628]">
              Windows Releases
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
