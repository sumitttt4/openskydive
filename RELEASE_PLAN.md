# OpenSkydive release plan

The first release should let a Windows user preview a task offline, choose a compatible vision model, run a short task under supervision and review the result.

## Current evidence

For 0.2.0, check [Windows CI](https://github.com/sumitttt4/openskydive/actions/runs/49778945444) and [installer validation](https://github.com/sumitttt4/openskydive/actions/runs/49778944176) on `1f65978`. A successful manual workflow can produce unsigned test installers. Confirm signing separately. Record actual results in the [verification guide](WINDOWS-VERIFICATION.md).

## 1. Build and install · P0

- [ ] Run the repository CI workflow on this revision. Require successful desktop and web builds, Vitest, Rust tests, packaging and the single-instance smoke test. Attach the workflow URL to the release checklist.
- [ ] On a clean Windows x64 account, install the NSIS build as the current user. Confirm WebView2 installation on a machine without it. Verify launch, upgrade, uninstall and signature status. Confirm the MSI separately.
- [ ] Start without a key. Open the first-run guide, load the scripted demo, run Dry-Run and verify no real input occurs. Restart and verify the dismissed guide can be reopened.
- [ ] Test the production site at 360, 768, 1366 and 1920 pixels with reduced motion enabled and disabled. Test all three simulation tabs. With a verified release the primary button should download the x64 setup file. If release metadata is missing or invalid, show the download status page without an installer. Windows installer prompts still apply.

Local commands from the repository root on a Windows build host with Node 22, Rust stable and the MSVC C++ tools:

```powershell
Set-Location apps/desktop
npm ci
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml --lib
npm run tauri build
Set-Location ../web
npm ci
npm run build
```

Use the runtime preparation steps in [.github/workflows/ci.yml](.github/workflows/ci.yml) before packaging. Check each command's exit status before continuing.

## 2. Provider routing and recovery · P0

- [ ] Test a local Ollama or LM Studio vision model, a custom streaming Chat Completions endpoint with image input, and one cloud model. Use a blank desktop with disposable data. Confirm the configured server gets the connection probe and the expected image request. A successful model-list response alone does not verify vision support.
- [ ] Change providers and server URLs. Check that the prior key disappears, an unknown vendor produces an error and a model ID containing a colon survives. Bare IDs now require an explicit prefix such as `openrouter:org/model`. Recheck any existing custom endpoints before use.
- [ ] Inject an empty plan, timeout, HTTP 401, HTTP 429 and HTTP 503 using a test provider. Expect up to two additional planning attempts within the turn budget for transient failures before commands. Expect no automatic replay after a command, failed dispatch, refusal or cancellation. A run without explicit completion must end as an error.
- [ ] Test double Escape, Stop, mouse interruption, approval decline and timeout. Verify a stopped stream dispatches nothing else. In Target App, focus the chosen window within five seconds, then switch windows during planning. Check that focus loss ends the run. Closing the target must never cause a monitor fallback. Target App uses screen coordinates and foreground checks, not OS-level isolation. Voice-only requests without a target must fail in this mode.
- [ ] Validate actual outcomes in disposable Notepad and Edge sessions. Compare the final text or page against the task and log unexpected side effects. Add independent task-specific outcome checks before claiming automatic verification.

## 3. Real demonstration · P0

- [ ] Open [tools/record-demo.html](tools/record-demo.html) locally in desktop Edge or Chrome on Windows. Choose a clean screen, hide notifications and keep credentials out of view. The recorder captures up to 60 seconds of silent video for local review.
- [ ] Use a real vision provider and a blank Notepad document. Ask for a three-item launch checklist. Show the proposed actions, a supervised live run, the resulting text and the history entry. Windows capture exclusion can hide the floating overlay. Keep the actual app and result visible.
- [ ] Discard failed takes. Review for private data. Save the successful WebM and verify playback. Add the reviewed clip with a poster, controls and text description to the landing page. Keep simulations clearly labeled until then.

## 4. Daily use · P1

- [ ] Set up a local speech model, hold the configured shortcut and speak a task. Verify listening, planning, approval, stop and completion states on the compact companion. Check both light and dark themes and repeat with two displays.
- [ ] Save a task, restart, load it, edit it and remove it. Loading must never execute it. Saved workflows currently store task text. A future multi-step editor should use individually reviewable steps and pause before consequential actions.
- [ ] Run once with screenshot saving off and once on. Check the previous screen image, outcome, step count and duration. Verify removal, history clearing, quota behavior and eviction after five images or the size cap. Screenshots are local, unencrypted WebView storage and can contain sensitive text. They apply to opted-in desktop form submissions, not voice or Target App. Add encrypted storage before expanding retention.

## 5. Sharing and preferences · P2

- [ ] Export a saved task list, inspect it for private details and import it into a clean profile. Confirm duplicates collapse, invalid files fail, and imported prompts require manual review and launch.
- [ ] For community submissions, propose a plain-language task in [workflows.ts](apps/desktop/src/workflows.ts) through a pull request. Include a safe test fixture and expected result. Review for secrets and hidden instructions. A hosted public catalog, moderation and search remain future work.
- [ ] Save a preference, restart and verify that it is included only when explicitly checked. Check the request and local history for the selected run. Clear it and confirm future requests omit it. Clear prior history separately. No automatic cross-session conversation recall is enabled.

## 6. 0.4 additions · P0

- [ ] Run every check in [WINDOWS-04.md](WINDOWS-04.md) on the candidate installer, including "say it once", money and delete prompts, and voice download, playback and fallback.
- [ ] After the release workflow publishes `v0.4.0`, update the pinned tag, file names and SHA-256 values in `worker/index.ts` so the download button serves 0.4.0. Until then it serves the verified 0.3.0 build.
- [ ] Post the launch pictures from [marketing/launch](marketing/launch/README.md) only after the installer is live.

## 7. Release decision

Record the tested commit, Windows build, model ID, installer checksum, test results and clip location. Hold the release for any unexpected input, wrong destination, credential crossover, missing stop control, broken installer or false success. Once reviewed, merge through the normal repository process. Publish a versioned installer only after release approval. If a regression appears, withdraw the affected download and restore the previous verified version.
