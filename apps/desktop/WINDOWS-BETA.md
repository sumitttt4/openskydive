# OpenSkydive Windows beta

Use a clean Windows x64 environment and disposable test documents. Keep any flagged download blocked. CI installers are unsigned test artifacts. Do not distribute them as public releases.

## Verification sequence

1. Run the CI workflow against the candidate revision. Require all three jobs to pass. The Windows packaging job checks that the app renders Mission Control with a speech runtime and that launching a second copy keeps the original open.
2. In Diagnostics, run the microphone test, activate a local speech model, check capture, and connect a provider. Preview the report. Verify that no private task, secret or image appears.
3. Install the native OpenCode executable on PATH, reopen the app and choose Providers → Set up OpenCode Free. The CLI must support standalone mode. Discovery is limited to explicitly free model IDs. A text test does not establish that the model can operate Windows.
4. In Mission Control, say “Find the search box” using Speak and Stop recording. Edit the transcript. Use Dry-Run and verify no input reached the target.
5. Open a disposable text document with a few pages. Select Target App and that document. Start Live, focus the document, and say “scroll down”. Check for one page movement. Switch windows and confirm commands do nothing there. Say “stop” or press Esc twice.
6. Start a fresh session and run 20 navigation requests and 20 model requests separately. Report failures and skips alongside P95. The Live panel measures successful input only. Target P95 is under 100 ms for capture, 300 ms for speech, 500 ms for first model output, and 2 seconds from speech end to first AI input. Time spent approving an action counts. OpenCode waits for the CLI response. A successful command dispatch does not prove a successful outcome.
7. In Team mode, review and edit a plan before starting. Deny one step, change focus, and change the document during another approval. Verify no stale input. If evidence is missing, inspect the app manually before trying again.
8. Record a real session using a clean desktop with private windows closed. Include the spoken request, approval, target document change and actual result. Keep simulated and measured footage clearly distinguished.

## Optional Windows probes

From apps/desktop after fetching runtimes, installing dependencies and building the desktop UI, run these separately. The first sends synthetic prompts to a free remote model. The second captures the current foreground window locally without saving frames.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --lib opencode_beta_probe -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml --lib capture_beta_probe -- --ignored --nocapture
```

## Release prerequisites

Configure Azure signing or the Windows certificate and password in the existing release workflow. For in-app updates also set repository variable TAURI_SIGNING_PUBLIC_KEY and secrets TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD using the same Tauri key pair. Back up the private key outside the repo. Never commit it.

Validate an upgrade between two test versions, a corrupted signature, a version mismatch and an update attempted during recording. A build without updater configuration can only open the GitHub release page. The Windows installer and the Tauri update use separate signatures. The download service trusts CI release metadata and does not independently scan binaries.

Only publish a fresh matching version tag after Windows verification. Confirm both signed installers, SHA256SUMS.txt, WINDOWS-SIGNED.txt, and latest.json when updates are enabled. Verify the production download and the installed publisher. Keep prior tagged assets unchanged.

## Claude Code on Windows

Install the native CLI using the [official setup guide](https://code.claude.com/docs/en/setup). Check that Windows finds the intended executable with `where.exe claude.exe`, then reopen the app.

- For interactive use, choose Providers → Claude CLI → Open Claude Code. Sign in using the CLI's own flow. The app does not import that session. No desktop task is forwarded to this terminal.
- For automated tasks, set your own ANTHROPIC_API_KEY in your Windows user environment and restart the app. Choose Haiku, Sonnet or Opus, test the connection, then save. Tests and planning use API credits. Team Mode makes separate planning, execution and review requests.
- This CLI path uses accessibility labels and task text. Avoid private windows. For image-based planning, select the separate Claude API provider.
- Start with a harmless Dry-Run. Try Team Mode on a disposable document only after checking the preview. If an older CLI rejects the flags, update the native CLI. The app does not retry with tools enabled.

Optional paid probe from apps/desktop with the key set and the native CLI installed

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --lib claude_cli_probe -- --ignored --nocapture
```

## Guide and private window capture

Select a connected provider and choose Guide in Mission Control. Pick a window, ask "Where is the search box?", choose Show me and focus that window within five seconds. Follow the instruction yourself. Ask again after the screen changes. Guide never dispatches mouse or keyboard actions. The offline demo supports Dry-Run only.

Guide and Target App use Windows PrintWindow for the selected window. A cloud provider may receive its contents and accessibility labels. Avoid sensitive documents. Some apps return incomplete or blank images. Check the preview before using Target App. A failed window capture must never retry as a desktop screenshot. Drive and Dry-Run still use monitor capture.

For a manual Windows check, overlap a disposable document with another window showing a distinctive test phrase. Preview the document and confirm the overlapping phrase is absent. Minimize the document and check that preview fails. Restore it and test Guide with the pointer parked away from search. Confirm the hint appears without pointer movement, clicks or typing. Repeat at 150% display scaling.
