# OpenSkydive Windows verification

Use this checklist twice. Try the existing beta first, then repeat with the signed launch candidate. An unsigned build can help find a bug but cannot establish that the release installer is ready.

## 1. Identify the build

- [ ] Sign in to GitHub with repository access. Open [the successful beta run](https://github.com/sumitttt4/openskydive/actions/runs/49773491242). Download **openskydive-windows-unsigned-ci-only** under Artifacts and extract the ZIP. The build is from commit `42beb13`, before the local 0.2.0 version change. If the artifact has expired, wait for a fresh build.
- [ ] Use a disposable Windows 10 or 11 x64 profile with no private documents. Leave any browser or Windows block in place. Do not change security settings to run an installer. Use a signed candidate for real-account testing on your main PC.
- [ ] Record the exact filename, installer type and commit. Start with the setup EXE for workflow links. Check the MSI separately on a clean profile. Opening the app twice should leave one responsive dashboard.

## 2. First five minutes

| Check | Action | Expected result |
| --- | --- | --- |
| Offline | Select the scripted demo and Dry-Run. Start a sample task. | A preview appears with no clicks, typing or sign-in. |
| Microphone | Open Diagnostics, test the microphone and speak. Install and activate a local speech model in Voice. | The meter responds. Speak and Stop recording produce an editable draft. |
| Guide | Connect a provider, select a blank Notepad window in Guide and ask “Where is the search box?” Choose Show me and focus Notepad within five seconds. | A hint or pointer appears. No input goes to Notepad. |
| Private capture | Put a second window containing ONLY-OTHER-WINDOW over Notepad. Inspect the selected Notepad preview. | The other window's phrase is absent. Minimizing the target must never switch to a desktop screenshot. |
| Supervised task | Choose Target App and a blank Notepad tab. Ask “Type the word Skydive once and leave the tab unsaved.” Focus Notepad. | Only the chosen tab changes. Verify the text yourself. |
| Stop | In another harmless task, change focus. Repeat and press Esc twice quickly while the app is planning. | No further input reaches either window. Already completed actions remain. |
| Live | In a disposable browser with two tabs, select Target App and start Live. Focus the target and say “next tab”, then “previous tab”. Drag the voice island. | One switch per command, no extra actions. “Stop task” interrupts a running task and keeps Live listening. “Stop” ends Live. |

Stop testing and record a failure for unwanted input, an unexpected focus target, another window appearing in private capture, or a failed emergency stop.

## 3. Verify connections individually

Use only accounts you intend to test. A successful connection check and a useful model response are separate results. Test a harmless Guide request with each provider you intend to advertise. Provider plan limits or charges may apply. Never include login links, tokens, codes, keys or private screen contents in a report.

| Provider | Steps and expected behavior |
| --- | --- |
| ChatGPT via Codex | Check that `where.exe codex.exe` returns a trusted installation. In Providers select ChatGPT via Codex. Sign in through Codex if needed, return to the app and run Test connection. Verify a ChatGPT plan is detected. Repeat after restarting. |
| ChatGPT direct | Choose ChatGPT → Continue with ChatGPT. The default browser should open. Cancel once, retry, finish authorization and select an eligible model. File Explorer, a file picker or an unexpected API-key prompt is a failure. Do not select a file. |
| OpenRouter | Use Continue with OpenRouter. Review permissions and billing before accepting. Verify a supported model responds. |
| Claude | Open Claude Code should launch its own terminal. Check automated tasks separately only if you intend to use API billing. |
| OpenCode | Use Connect OpenCode with the native CLI. Discover available models and test one. Record missing models separately from login failures. |
| Cursor and Antigravity | Check `where.exe cursor-agent.exe` and `where.exe agy.exe`. Choose Local ACP agent and the matching CLI. Run Test connection. An installed editor alone may not supply the executable. |
| Local AI | Start Ollama or LM Studio with a local vision model. Refresh local models and test the model you loaded. |
| Manual | Choose Add provider. Verify the endpoint, model ID and billing. Check that changing providers clears the previous key. |

## 4. Website and release rehearsal

- [ ] On the candidate site, test 360, 768, 1366 and 1920 pixel widths, keyboard navigation and reduced motion. Switch between Email, Browser and Notes. Confirm the simulation never acts on the PC.
- [ ] Open the new Skydive comparison from Blog. Check the provider links and workflow library. With the EXE installed, Try in OpenSkydive should offer a draft for review, with no automatic execution. Edit a prompt and use Copy prompt. Test this fallback with MSI too.
- [ ] Before making GitHub public, review the repository and its history for material unsuitable for publication, confirm licensing and check public issue and support links.
- [ ] After approval to push, rerun CI on the exact candidate. Configure Windows signing through Azure or a Windows signing certificate in GitHub Actions settings. Keep signing material out of source control. Tauri updater signing is separate.
- [ ] For a nonpublishing signing rehearsal, use the manual Release Windows Installers workflow on the candidate branch only after approval. Require a signed artifact. A successful unsigned rehearsal does not count.
- [ ] Verify both signed installers on a clean Windows PC. Run the following read-only checks in the extracted signed artifact folder. Both signature statuses must be Valid, the publisher must be expected and the hashes must match SHA256SUMS.txt.

```powershell
Get-ChildItem -File -Path *.exe,*.msi | Get-AuthenticodeSignature |
  Select-Object Path,Status,@{Name='Publisher';Expression={$_.SignerCertificate.Subject}}
Get-ChildItem -File -Path *.exe,*.msi | Get-FileHash -Algorithm SHA256
Get-Content -Path .\SHA256SUMS.txt
```

- [ ] Check clean install, upgrade from the previous version, startup, microphone permissions and uninstall. Verify each installer independently.
- [ ] Only on launch approval, publish the matching release tag. The proposed version is 0.2.0 and its tag would be v0.2.0. The tag triggers publication. Verify the final downloaded files again.
- [ ] Confirm the public release contains one x64 setup EXE, one x64 MSI, SHA256SUMS.txt and WINDOWS-SIGNED.txt from the signing workflow. The Worker requires valid release metadata and matching asset digests. Never create the marker manually.
- [ ] After the repository and release are public and the Worker is deployed, check /api/release for available=true and the expected version. Download both files while signed out of GitHub. Confirm publisher and SHA-256 again. Hold promotion if either download fails.

## Record one line per test

Build or commit | Windows version and display scale | EXE or MSI | test | provider | pass, fail or skipped | expected and actual outcome

For a failure include the exact step, reproducibility and sanitized error message. Record any unexpected app or file change. A skipped test remains unverified.
