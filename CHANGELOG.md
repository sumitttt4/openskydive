# Changelog

## 0.6.3 (Windows)

- **Voice in the tray.** Recover from stalled audio and temporary device errors, interrupt a spoken reply with an addressed stop command, and copy timing counters. More Hindi and Hinglish phrases are recognized after transcription.
- **Tasks and memory.** Queue tasks for an explicit start, review recent results and use optional conversation memory. Ambiguous recipients still need clarification.
- **Local Windows controls.** Navigate browser tabs, check the destination of supported browser actions and create folders or empty text files in Documents without overwriting existing items.
- **Assistant controls.** Monitor activity in the floating capsule, review progress and manage memory and scheduled tasks in the dashboard.
- **Routines and briefings.** Demonstrate app switches, review shared routine files and schedule a daily briefing or a dated notes file while OpenSkydive is running.

## 0.6.2 (Windows)

- **Keep listening in other apps.** Turn on Keep listening with a local speech model. Closing the dashboard to the tray keeps the mic active. Start each new task with “Hey Skydive” or your chosen wake name. Say “Hey Skydive, stop listening” or use Stop in the tray to switch it off.
- **Get a head start.** With a fast local model and Do it for me, a known app can start opening while you finish saying “Hey Skydive, open Chrome and search for…” The Speak button still lets you review a draft.
- **Change a running task.** Say “Hey Skydive, instead use blue” during a supported desktop task. Say “Hey Skydive, stop task” to end the task and keep listening.
- **Pick up interrupted work.** Say “Hey Skydive, continue” or choose Continue task in Run History for an eligible Do it for me task. OpenSkydive saves the goal, recent steps and notes locally, checks the screen again and requires fresh approvals. Use the original provider and model. Clear history removes saved progress.
- **See what happened.** Mission Control shows microphone status, partial speech and the newest steps first. Windows gets a brief chance to focus a text field before typing begins. A stalled planning request can retry once before any input.

## 0.6.1 (Windows)

- **Voice no longer hangs on slow PCs.** A small, fast English speech model now comes with the app. It answers when your chosen model is slow on your PC, still loading or stuck for 4 seconds. Whisper Large always hands English over to it, unless you turned on translation. Other languages keep the model you chose.
- **You can always stop.** While it says "On it", press Esc, the shortcut or the Stop button to forget what you said.
- **Keeps listening after a task.** With "Keep listening" on, just say the next task within 15 seconds, without the name. "Thanks" or "that's all" goes back to waiting for the name. It waits until its own spoken reply is over, and one failed phrase no longer turns listening off.
- **Voice works right after install.** English needs no separate download. The installer is larger because of this.
- **Shows how far it is.** For a task with several parts, the pill, the cursor and the action timeline show progress such as "2/8 done" and the part it is working on. The AI does the counting.
- **New cursor.** While it works, an orange cursor glides in under a parachute, names what it is about to click, and lands with a ring when it clicks.
- **Real logos** for ChatGPT, Claude, Gemini and the other AI services.
- **New Welcome screen**, in the look of the website.
- **Diagnostics shows speech times.** The report lists how long the last phrases took and which model answered, never what you said.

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
