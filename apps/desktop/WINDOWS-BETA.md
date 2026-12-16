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

## Windows parity verification

Use a test account, two disposable documents and an empty browser profile. Do not use personal data or real recipients. Record the version, provider, model and scaling for each check.

| Test | Expected result |
| --- | --- |
| Open a previous profile with synthetic provider and speech keys | Reopen twice. Both integrations work. The app_settings row starts with sealed-v1 and contains neither sample key. Backup JSON contains neither. Changing the endpoint in a backup never transfers a key. |
| Disable access to the test vault | Settings cannot be unlocked or replaced. Restore access before continuing. |
| Open Voice & Hotkey and enable spoken replies | Completed Guide hints play through a local Windows voice. Esc in Mission Control silences playback. Recording interrupts it. Restart to confirm the preference persists. |
| Choose Guide, select a restored window and enable Background hint | Get hint leaves focus in Mission Control. No overlay, pointer movement, typing or click. Cover the window, then repeat. Its own contents alone should appear in the test provider request. |
| Change the selected document title, minimize or close it | A stale selection fails before planning. Refresh the list. Never retry as a desktop capture. |
| Add a disposable app to Sensitive apps | Selecting it or focusing it for monitor capture stops the planner before model traffic. A full monitor can still include other apps. Close them. |
| Start Live on a disposable document | Go to the top sends Home and go to the bottom sends End. In an editor these may move within a line. Test wake mode, focus loss and held modifiers separately. |
| Interrupt streamed Vosk or Deepgram speech | A partial stop may end Live. Partial typing, send and click must never execute. |
| Compare Live timings with the recording | Count request errors, skipped requests and runs without observed input separately. The last category includes read-only results. Manually score the final document after every task. |

Background hints are read-only. Keep foreground Target App for actions. The planner can see the selected window. Never enable replies around people who should not hear the screen contents.

Release CI checks the signed NSIS installation against the built executable and publisher. Independently install the MSI on a fresh Windows machine. Test both an upgrade and uninstall. The Worker requires GitHub SHA-256 digests for both installers and matching CI checksums and version marker. Missing metadata keeps downloads unavailable. This check does not detect malware.

## Video comparison and browser handoff

Use the signed NSIS candidate on a disposable Windows profile. Record build SHA, CPU, recognizer, provider/model, network, cold/warm state, all attempts and uncut elapsed time. Do not record private login URLs, personal messages or credentials.

1. Try ChatGPT sign-in with a default HTTPS browser. Test cancellation, retry and Manual browser sign-in with no browser auto-launch. Paste the link on the same computer and confirm the account returns a usable model. A file prompt is a failure. Test an expired link and ensure no fallback charges.
2. Open scripts/voice-benchmark.html locally in a browser. With a speech model installed, select Target App, choose that browser, enable Rapid arrows and start Live. Focus the page and speak left, down, left, up, left, down, right in five seconds. End Live and record the received sequence, extra/missed keys and P95 navigation (goal under 300 ms). Repeat three times. Page time measures key arrivals only. Count silent misses against the 21 expected inputs. Repeat with the actual game at 0:43 and inspect tile movement.
3. In a disposable email draft without recipients, dictate a haiku, say “instead, use the word Skydive” and request underlining. Verify the visible draft and that nothing was sent. Repeat with a second approved window, with continuity off then on. Only explicitly selected windows should follow focus between tasks.
4. Test the diagram, paused video frame, and design tasks separately. Ask about visible labels, point to the relevant part of the frame, then draw a clock and revise its second hand in a blank design document. Record wrong targets, prompts for help, failed corrections, whether the saved file reopens correctly, and actual completion time. A single still does not demonstrate video understanding.
5. Try all eight website links with the app closed and running. Confirm that a new draft requires approval, does not run and opens in Dry-Run. Edited prompts must use Copy prompt. Test the copy fallback on MSI and older installations.
