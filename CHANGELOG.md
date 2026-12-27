# Changelog

## 0.6.0 (Windows)

Includes everything in 0.5.2: faster speech to text, routines, your own wake name, more voices and private-screen protection.

- **Opens while you talk.** Say "Open YouTube and search for lo-fi" and YouTube starts opening before you finish the sentence. It only does this in Do it for me, for apps and sites it knows, and never with your own cloud speech key. Esc cancels.
- **Change your mind mid-task.** Press the shortcut while a task runs and say what to change, such as "actually, make it red". The task holds while you speak, then goes on from where it is. "Stop" ends it, "continue" carries on. A step waiting for approval still needs its own answer.
- **No more "Transcribing".** The pill shows your words and starts. A command that only opens something begins 0.6 seconds after you stop talking.
- **Waits for the right thing.** Tasks can wait for a word to appear or disappear, such as "Uploading", and go on the moment it does. The next look also waits until the screen stops moving, for up to 1.2 seconds.

## 0.5.2 (Windows)

Includes everything planned for 0.5.0 and 0.5.1, which were not published.

- **Speech becomes text while you talk.** Each pause is transcribed in the background, so the words are usually ready the moment you finish, and the pill shows them as you speak. This happens on your PC only, never with your own cloud speech key.
- **Starts sooner after you stop talking.** A command that sounds finished, such as "Open Chrome", ends after 1 second of silence instead of 2.5. Unfinished sentences and dictated text keep the longer wait. Tap the shortcut again to start at once.
- **Faster speech to text.** Uses your processor's real cores instead of overloading it, and stays on the fast path after a slow first load. The speech model stays loaded for two hours instead of 30 minutes.
- **Background talk no longer slows you down.** With "Keep listening" on, only the first three seconds are checked for the name, and your own recording always goes first.
- **Says when it is loading.** The pill shows "Loading speech model" on first use instead of "Transcribing".
- **Call it what you like.** Choose your own name in Voice & hotkey, then say "Hey" and that name. "Hey Skydive" keeps working.
- **Eight more talk-back voices.** Spanish (Spain and Mexico), French, German, Italian, Brazilian Portuguese, Polish and Vietnamese. The AI is asked to answer in the language you use.
- **Accents and Hindi are read correctly.** Natural voices now receive the text directly instead of through the Windows code page.
- **Routines.** Say "When I say good morning, open Outlook then Google Calendar". After that, "good morning" runs both. Steps that only open an app or site don't use your AI. Edit routines in Mission Control.
- **Hey Skydive can stay on.** Turn on "Keep listening" in Voice & hotkey to run what you say without a draft. It is off by default, and speech is recognized on your PC.
- **Better in browsers.** Switches to a site's tab when it is already open, and reads the visible page text as well as the screenshot.
- **Private things stay private.** API keys, tokens and card numbers are masked in screen text. Password boxes and visible secrets are blacked out in screenshots. OpenSkydive stops on password managers, banks and payment pages.
- **Faster turns.** ChatGPT commands run as they arrive, and connections are opened early and reused.
- **Chat line breaks.** A new line inside a chat message no longer sends it early.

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
