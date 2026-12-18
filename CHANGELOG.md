# Changelog

## 0.4.0 (Windows)

### Faster and calmer runs
- **Say it once.** If your request names the action ("post this on X", "send it to Maya", "reply", "share"), that one Post, Send, Reply or Share click (or Ctrl+Enter) runs without a second prompt, once per run. Payments, deletes, purchases and account changes always ask.
- **Approvals in the pill.** Flagged steps ask next to the task. The prompt stays open briefly so a stray click can't approve it.
- **Faster typing.** Text goes in short batches instead of one key at a time. Typing still stops on mouse movement, a key press or a field change.
- **Reliable stop and resume.** Stop ends queued actions immediately. Resume picks the task up from the current screen.

### Voice
- **Free natural talk-back voices** that run on the PC: Amy, Ryan, Lessac (US English), Alba (UK English), Priyamvada and Pratham (Hindi). About 61 MB each, SHA-256 checked, no account. Windows voices remain the fallback.
- The Alt+Space listening pill was rebuilt: clearer states and no more error spam.

### Design
- New brand system: one typeface (Inter) everywhere, no monospace, Hugeicons throughout.
- Redesigned onboarding, Mission Control, task pill and every settings page.
- A live fluid orb shows listening, thinking, acting and done.

### Safety
- Closed several blocklist gaps in the Windows safety gate.

### Runtime
- Speech runtime pinned to sherpa-onnx v1.13.8, which includes the offline TTS runner and the espeak-ng data needed by the voices. CI, release and installer checks verify both.

### Website
- New landing demo video and a "What's new in 0.4" page.
