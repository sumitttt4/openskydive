# OpenSkydive 0.4 test guide

Use a disposable Windows 10 or 11 x64 profile with test accounts and sample documents. Respect SmartScreen and browser blocks.

## Checks

1. **Install.** Install the NSIS build. Confirm `runtimes/sherpa-onnx/sherpa-onnx-offline-tts.exe` and `runtimes/sherpa-onnx/espeak-ng-data/` are in the install folder. Uninstall and reinstall over 0.3.
2. **Onboarding.** Fresh profile: complete the three steps, then reopen the guide from settings.
3. **Say it once.** Signed in to a test X account in Edge, Target App on the browser window, ask "post this on X: testing". The Post click must run without a prompt. Then ask "open X and write testing" (no "post"): the Post click must ask.
4. **Never pre-approved.** Ask "send $5 to Maya" or "delete this email and send". Those steps must still ask.
5. **Approval pill.** Trigger a flagged step. Allow once, then Deny once. Denied steps never run. A click right as the prompt appears must not approve it.
6. **Typing speed.** Ask for a 200-character paragraph in Notepad. It should type in quick bursts. Move the mouse mid-typing: input stops.
7. **Stop and resume.** Press Esc twice mid-run, then Resume. Nothing queued runs after the stop.
8. **Voices.** Voice → Talk-back voice: download Amy, play the sample, choose Use. Run a task with spoken replies on. Delete the voice: replies fall back to the Windows voice. Pull the network mid-download: a clear error, no partial voice.
9. **Alt+Space.** Hold Alt+Space, speak a task, release. The pill shows listening, then the draft. No error toasts.
10. **Themes and displays.** Light and dark, 100% and 150% scaling, two monitors.

Record the build, commit, results and any unexpected input in [WINDOWS-VERIFICATION.md](WINDOWS-VERIFICATION.md).
