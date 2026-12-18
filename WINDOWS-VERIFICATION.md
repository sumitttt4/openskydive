# OpenSkydive 0.4.0 Windows Verification Guide

Test the exact Windows x64 candidate installer you intend to ship (both NSIS setup EXE and WiX MSI). Keep unsigned test builds clearly labeled and test unsigned artifacts on an isolated Windows 10 or 11 x64 environment without private documents. Never instruct users to disable Microsoft Defender or SmartScreen.

## 1. Candidate Build & Signing Gate

- **Target platforms**: Windows 10 and Windows 11 (x64).
- **Automated CI verification** (`.github/workflows/ci.yml`):
  - `web-and-desktop-ui`: Vitest suite, TypeScript + Vite build, 20-repetition voice benchmark (`bench-voice.ts`), Live speech benchmark (`bench-live.ts`), Cloudflare Worker release gate tests, Next.js website build, and `node tools/check-launch.mjs`.
  - `rust-windows`: `cargo test --lib` (deterministic router, cached app discovery, UIA/capture filtering, Gemini thinking/headroom, speech download validation, safety gate, IPC bounds, 44.1 kHz & 48 kHz resampling).
  - `package-windows`: bundles `sherpa-onnx` and `whisper.cpp` runtimes + DLLs, builds NSIS EXE and WiX MSI, installs silently on `windows-latest`, runs `test-installed-app.ps1` (verifies bundled exes + DLLs, protocol handler, dashboard startup readiness, and single-instance handoff), and uploads `openskydive-windows-unsigned-ci-only`.
- **Code signing gate (required before stable public release)**:
  - OpenSkydive currently has no approved trusted signing certificate (SignPath eligibility / Azure Trusted Signing pending).
  - Stable public download routes must remain gated until signed EXE, signed MSI, `SHA256SUMS.txt`, and `WINDOWS-SIGNED.txt` are produced by the signing workflow.
  - Verify signed installers before promotion:

```powershell
Get-ChildItem -File -Path *.exe,*.msi | Get-AuthenticodeSignature |
  Select-Object Path,Status,@{Name='Publisher';Expression={$_.SignerCertificate.Subject}}
Get-ChildItem -File -Path *.exe,*.msi | Get-FileHash -Algorithm SHA256
Get-Content -Path .\SHA256SUMS.txt
```

## 2. Hero Benchmark Scenario

1. Install OpenSkydive on Windows 10/11 x64 and launch Mission Control.
2. Connect ChatGPT or Gemini (Google AI Studio API key, Flash model recommended).
3. Install and self-test a local speech model in **Voice & Hotkey** (`Test` button passes).
4. Switch to **Control desktop** and say or type:
   > Open Chrome and search for the best laptops under ₹60,000
5. Expected result: Chrome opens or focuses directly via the deterministic local router without unnecessary VLM screenshot round trips, navigates to the search results, verifies the browser window and destination title, and completes within seconds.

## 3. Windows End-to-End Acceptance Matrix (E01 - E30)

Use disposable test applications and blank documents. Record pass, fail, or blocked per row.

| ID | Scenario | Expected Result |
|---|---|---|
| E01 | Open Notepad | Notepad opens locally and is verified in foreground |
| E02 | Open already-running Notepad | Existing Notepad window is restored/focused without spawning duplicates |
| E03 | Open Chrome | Google Chrome opens or focuses and is verified |
| E04 | Open GitHub | Default browser opens `https://github.com` and destination is verified |
| E05 | Open Chrome and visit GitHub | Chrome opens and GitHub title is verified |
| E06 | Type a short sentence in blank Notepad | Exact text appears once with zero dropped characters (15 ms cadence) |
| E07 | Dictate a new task after an existing draft | Previous draft is replaced cleanly; Restore and Append buttons work |
| E08 | Stop during planning | Emergency stop cancels stream immediately; zero input dispatched |
| E09 | Stop during typing | Typing halts immediately; no further keystrokes |
| E10 | Switch focused window in Control one window | Scoped automation stops immediately without acting on the other window |
| E11 | Disconnect microphone during capture | Clear recovery error shown without crashing |
| E12 | Disconnect internet | Safe failure on cloud provider; local commands & local speech still work |
| E13 | Invalid Gemini API key | Actionable message shown; API key never appears in UI or logs |
| E14 | Switch AI provider | Credentials remain isolated per provider; switches safely back to Preview |
| E15 | Interrupt speech model download (Cancel) | Partial `.part` file cleaned up; Retry downloads cleanly |
| E16 | Corrupt or HTML speech download response | Rejected before activation; existing working model preserved |
| E17 | Restart application | Settings, saved accounts, and installed speech models persist |
| E18 | Press Esc twice quickly during Drive run | Active automation halts and held modifiers/buttons are released |
| E19 | Run in Preview only | Zero keyboard or mouse input injected |
| E20 | Deny sensitive confirmation prompt | Flagged action never executes |
| E21 | Move or resize target window mid-task | Coordinates revalidated; stops safely on focus/target mismatch |
| E22 | Multi-monitor & mixed DPI (100% - 200%) | Correct display and physical coordinates targeted |
| E23 | Background fan noise during Live | Adaptive noise floor prevents repeated unintended triggers |
| E24 | 400 ms pause mid-command | Full command preserved as one utterance |
| E25 | Duplicate run submission | Second request rejected cleanly while first run is active |
| E26 | Provider timeout / 429 rate limit | Bounded recovery with actionable error message |
| E27 | Missing speech runtime | Clear reinstall / repair instructions shown |
| E28 | Switch Dark (#000000) / Light theme | All dropdowns, dialogs, and buttons remain readable and consistent |
| E29 | Quit OpenSkydive from tray during active task | Active run stops, Codex/ACP child processes terminate, held keys released |
| E30 | Install 0.4.0 over previous version & uninstall | Supported settings preserved; uninstall leaves clean state |
| E31 | "Post this on X" with Target App on a test account | Post click runs without a prompt, once per run |
| E32 | "Send $5" or "delete and send" | Payment and delete steps still ask |
| E33 | Download, sample, use and delete a natural voice | Plays locally; falls back to the Windows voice after delete |
| E34 | Installed runtimes | `sherpa-onnx-offline-tts.exe` and `espeak-ng-data/phontab` present |

## 4. Provider Verification Matrix

- **ChatGPT (browser sign-in)**: Verify browser opens, cancel once, retry, complete authorization, confirm model list loads, run a harmless Preview and Guide request.
- **Gemini (Google AI Studio API key)**: Click `Get a Google AI Studio key`, paste key, click `Find Gemini models`, select a Flash model (`gemini-2.5-flash`), verify Preview and Guide work with zero empty `MAX_TOKENS` replies. Confirm API billing disclaimer is clear.
- **Ollama / LM Studio**: Verify local model discovery at `localhost:11434` / `localhost:1234` and vision task preview.
- **Codex CLI / ACP agents (OpenCode, Cursor, Antigravity, Devin)**: Confirm detection, connection test, and clean termination on app quit.

## 5. Voice & Accent Hardware Checklist

Test with a real laptop mic, USB mic, and Bluetooth headset across:
- Quiet room, ceiling fan, laptop fan, mechanical keyboard.
- Indian English (Parakeet TDT v3 or Whisper Large v3 Turbo with `en`).
- Hindi and Hinglish (Whisper Large v3 Turbo with `auto` or `hi`).
- Short commands (`Open Chrome`, `Scroll down`, `Next tab`) and mid-task interruption (`Stop task`, `Cancel that`, `Instead, open Notepad`).

## 6. Test Log Format

```text
Commit | Windows Version & DPI | Installer (EXE/MSI) | Test ID | Provider | Result (Pass/Fail/Blocked) | Notes
```
