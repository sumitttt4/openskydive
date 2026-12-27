# OpenSkydive for Windows

[All-day assistant and Windows acceptance test](apps/desktop/ALL-DAY.md) · [0.4 test guide](WINDOWS-04.md) · [Changelog](CHANGELOG.md) · [0.3 test guide](WINDOWS-03.md) · [Windows test walkthrough](WINDOWS-VERIFICATION.md) · [Release plan](RELEASE_PLAN.md) · [Local demo recorder](tools/record-demo.html)

Open-source (Apache 2.0), model-agnostic real-time voice and screen agent for Windows - built natively with **Tauri v2, Rust, Win32, Windows UI Automation, and React 19**.

Speak or type what you want on Windows. OpenSkydive streams your screen and Windows UI Automation control tree to **a compatible vision model** (OpenRouter, Google Gemini, OpenAI, Anthropic, Ollama, LM Studio, or vLLM), shows a live click-through companion overlay on your desktop, and can execute proposed actions under your supervision.

## Key Capabilities

- **Windows-First, Single `.exe` Installer (Zero Python)**: Pure Rust backend inside Tauri v2. Ships as native NSIS `.exe` and `.msi` installers with zero Python runtime or `.venv` setup.
- **Choose a vision model with an explicit `vendor:model` ID**:
  - `demo:scripted` (works offline with zero API key right out of the box)
  - `openrouter:google/gemini-2.5-flash` (or any OpenRouter vision model)
  - `gemini:gemini-2.5-flash`
  - `openai:gpt-4o`
  - `anthropic:claude-sonnet-4-20250514`
  - `ollama:qwen2.5vl:7b` / LM Studio / vLLM (check your actual endpoint before sharing screen content)
- **Built-in Offline Voice Input**: Reuses WASAPI audio capture (`cpal`) + local offline Parakeet TDT v3 / Whisper Large v3 Turbo speech recognition. Hold `Alt + Space` anywhere on Windows to speak a task directly to OpenSkydive.
- **Windows-Native Grounding & Capture**:
  - Multi-monitor & Per-Monitor DPI-aware virtual desktop coordinate mapping (`MOUSEEVENTF_VIRTUALDESK`).
  - Frame-diff change gating (`FrameGate`) so unchanged frames are flagged.
  - `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` so OpenSkydive's own Notch/Bar and Stage overlay never pollute screenshots.
  - Windows **UI Automation (`IUIAutomation`)** control extraction (buttons, edits, tabs, links) with automatic password-field redaction (`IsPassword`) and Admin/UIPI elevation detection.
- **Safety First**:
  - **Dry-Run by default**: plans steps and renders the live animated Stage overlay without injecting any mouse or keyboard events.
  - **Drive Mode & Target-App Mode**: live Windows `SendInput` execution or window-scoped capture.
  - **Windows Safety Gate**: hard-blocks destructive PowerShell/CMD payloads (`Remove-Item -Recurse -Force`, `rd /s /q`, `format`, `diskpart`, `reg delete`, `irm ... | iex`), requires confirmation for `Alt+F4`, `Shift+Delete`, sensitive apps (`powershell.exe`, `cmd.exe`, password managers), and risky UIA buttons (`Send`, `Delete`, `Buy`, `Pay`). A Post, Send, Reply or Share button the request itself names is allowed once per run; money, delete and account actions always ask.
  - **Emergency stop**: dedicated `WH_KEYBOARD_LL` + `WH_MOUSE_LL` hook thread. Press **`Esc` twice** within 850ms to request a stop. Move your mouse or press a key to auto-pause Drive mode.

## What's new in 0.4

- **Say it once**: "post this on X" or "send it" counts as approval for that one Post or Send click. Money, deletes and account changes always ask.
- **Approvals in the task pill**, faster batched typing and a reliable stop and resume.
- **Free natural talk-back voices** (Piper voices via sherpa-onnx, about 61 MB each) that run fully on the PC.
- A redesigned app: one typeface, Hugeicons and a live fluid orb.

See the [changelog](CHANGELOG.md) and the [0.4 test guide](WINDOWS-04.md).

## Windows 0.3 testing preview

Start with **Load offline demo** and choose **Dry-Run**. For a local reminder, type “Remind me in five minutes to stretch” and choose **Set local reminder**. Keep the dashboard running.

- **Standby** listens locally for up to 15 minutes and prepares a draft. It requires a local speech model. The system tray can end standby and Live. Turn on **Keep listening for "Hey Skydive"** to leave it on and run tasks without a draft. Set **Name to call** to use your own name instead of Skydive.
- **Routines** run several steps from one phrase: "When I say good morning, open Outlook then Google Calendar".
- **Assistant** saves encrypted preferences and reminders and offers an optional 500-event activity log. Review drafts before sharing. Run History is separate.
- **Parallel plans** can prepare three requests through supported CLI agents. Review results individually. Only one task controls desktop input.
- **Safety & Hooks** offers Windows Hello for flagged actions. Stay present and test with sample data.

See [download availability](https://openskydive.live/download) for published installers. Development builds can differ from public releases.

## Windows beta

Start with a blank Notepad tab. Guide suggests one step at a time and leaves input to you. Target App can click and type in the selected window. Keep private information off screen. Cloud vision providers may receive screenshots even during Dry-Run.

The beta can check a ChatGPT sign-in through the native Codex CLI. Local ACP agents receive task text and accessibility labels. Provider usage limits apply. See the [Windows walkthrough](WINDOWS-VERIFICATION.md) for connection checks, limits and launch criteria.

## Website and Windows downloads

The root `wrangler.jsonc` configures the Cloudflare Worker in `worker/index.ts` and static assets in `apps/web/out`. A static export alone cannot serve the release API or validate installer metadata. Use the production branch approved for launch. Keep release tags separate from site changes.

Local verification from the repository root with Node 22.18 or newer

```sh
npm --prefix apps/web ci
npm --prefix apps/web run build
node tools/check-launch.mjs
node --experimental-strip-types --test worker/release.test.mjs
```

These commands build and check files locally. For release rehearsal, follow the [release plan](RELEASE_PLAN.md).

## Everyday use

In Mission Control, load the offline demo for a first Dry-Run. For live tasks, choose a provider in Models, set its URL before entering a key and test the connection. Changing provider or URL clears the saved key. Use `lmstudio:your-model-id` or `openai-compatible:your-model-id` with your actual model ID. Custom servers need image input and streaming Chat Completions. A connection test alone cannot establish model compatibility.

Save reusable task prompts in Workflows. Import and export a JSON array of up to 50 plain strings of 2,000 characters each. Inspect shared prompts before running them. Personal preferences are local and shared only for a selected typed run. If included, they also appear in history. Optional pre-run screenshots are retained locally without encryption, up to five within a storage cap. Avoid sensitive windows and clear snapshots in History. Cloud providers still receive screen content during Dry-Run.

## Project Structure

```text
openskydive/
├── apps/
│   └── desktop/
│       ├── src/                        # React 19 + Tailwind CSS v4 (Mission Control, StageOverlay, Capsule)
│       └── src-tauri/
│           └── src/
│               ├── agent/
│               │   ├── capture.rs      # Multi-monitor Win32 capture, FrameGate, WDA_EXCLUDEFROMCAPTURE
│               │   ├── uia.rs          # Windows IUIAutomation tree + UIPI elevation check + password guard
│               │   ├── hooks.rs        # Win32 WH_KEYBOARD_LL + WH_MOUSE_LL double-Esc killswitch & pause
│               │   ├── commands.rs     # Streaming line-by-line command DSL parser
│               │   ├── safety.rs       # Windows safety gate (deny/confirm/allow rules + UIA target risk)
│               │   ├── executor.rs     # DPI-aware SendInput VIRTUALDESK + smooth glide + Dry-Run mode
│               │   ├── providers.rs    # Streaming HTTP adapters (OpenRouter, Gemini, OpenAI, Anthropic, Ollama, Demo)
│               │   └── loop_runner.rs  # Async streaming planner <-> safety <-> executor loop
│               ├── audio.rs            # WASAPI audio capture
│               ├── transcribe.rs       # Local Parakeet / Whisper + BYOK STT
│               ├── storage.rs          # Local SQLite settings & agent run history
│               └── lib.rs              # Tauri v2 commands, tray, shortcuts, voice-to-agent routing
├── .github/workflows/                  # Automated Windows CI & NSIS/MSI release builds
├── LICENSE                             # Apache 2.0
└── NOTICE                              # Attributions (BetterWispr, Freefall)
```

## Local Development on Windows

Prerequisites:
- Node.js 20+
- Rust stable (`rustup`)
- Visual Studio Build Tools 2022 with **Desktop development with C++** (MSVC linker `link.exe`)

```powershell
cd apps\desktop
npm install
npm run tauri dev
```

Run tests:

```powershell
# Frontend unit tests (Vitest)
cd apps\desktop
npm test

# Rust backend tests (requires MSVC Build Tools on Windows)
cd apps\desktop\src-tauri
cargo test --lib
```

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
