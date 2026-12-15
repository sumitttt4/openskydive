# OpenSkydive for Windows

[End-to-end plan and Windows verification checklist](RELEASE_PLAN.md) · [Local demo recorder](tools/record-demo.html)

Open-source (Apache 2.0), model-agnostic real-time voice and screen agent for Windows - built natively with **Tauri v2, Rust, Win32, Windows UI Automation, and React 19**.

Speak or type what you want on Windows. OpenSkydive streams your screen and Windows UI Automation control tree to **a compatible vision model** (OpenRouter, Google Gemini, OpenAI, Anthropic, Ollama, LM Studio, or vLLM), shows a live click-through companion overlay on your desktop, and executes actions safely line by line.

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
  - **Windows Safety Gate**: hard-blocks destructive PowerShell/CMD payloads (`Remove-Item -Recurse -Force`, `rd /s /q`, `format`, `diskpart`, `reg delete`, `irm ... | iex`), requires confirmation for `Alt+F4`, `Shift+Delete`, sensitive apps (`powershell.exe`, `cmd.exe`, password managers), and risky UIA buttons (`Send`, `Delete`, `Buy`, `Pay`).
  - **Unbreakable Win32 Killswitch**: dedicated `WH_KEYBOARD_LL` + `WH_MOUSE_LL` hook thread. Press **`Esc` twice** within 850ms to halt immediately; move your mouse or press a key to auto-pause Drive mode.

## Cloudflare Pages · openskydive.live

The website in `apps/web` exports static files. The desktop app builds separately.

For automatic builds, import this repository in Cloudflare Pages using Git integration. Choose the branch with these changes (`design/windows-task-preview` until merged, then `main`). Set the root directory to `apps/web`, the build command to `npm run build`, the output directory to `out` and `NODE_VERSION` to `22`. Use the project name `openskydive`. No API keys, Functions or Next.js runtime adapter are needed.

For local preview with Node 22:

```sh
cd apps/web
npm ci
npm run preview
```

To publish manually from this directory, run `npx wrangler login` and `npm run deploy`. For a new Direct Upload project, first run `npx wrangler pages project create openskydive` and select the intended production branch. Use Git integration from the start if you want automatic builds. Wrangler uses the current branch for deployment, so a branch other than the configured production branch creates a preview.

After the first deployment, open the Pages project's Custom domains panel and add `openskydive.live`. The apex domain must use Cloudflare nameservers in the same account. Verify the domain is active and HTTPS works. The production canonical URL is already configured in the web layout.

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
