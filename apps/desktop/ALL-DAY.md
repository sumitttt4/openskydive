# All-day assistant on Windows

Enable **Keep listening** under **Voice & Hotkey**. Set **Name to call** to Jarvis if you prefer. Wake listening uses a local microphone and speech model. Anyone within earshot can give commands. Use a test account with disposable windows, avoid private data and check the selected provider before using Drive. Tasks that need a planner can send screen content to that provider.

## Everyday commands

| Say after the wake phrase | What happens |
|---|---|
| “Stop speaking” or “बोलना बंद करो” | Stops a spoken reply. During playback, only addressed stop phrases are accepted. Wait for silence before the next request. |
| “Stop listening” | Turns off the wake mic. The tray stop also ends an active desktop task. |
| “Queue open Notepad” then “Run next” | Adds an encrypted queue entry, then starts one task in its original mode, model and endpoint. You can queue work during a run. |
| “Continue” | Offers the latest resumable Drive task to the original provider after its identity checks. The agent observes the window again. |
| “Briefing” | Summarizes reminders through today, queued tasks and recoverable tasks in recent history. It can read the next reminder out loud. |
| “Read that” | With conversation memory enabled, reads the previous result for this provider locally. |
| “Now send that to him” | Asks for a named recipient. Review the earlier result and choose whether to share it before running. |
| “Chrome kholo”, “क्रोम खोलो”, “अगला टैब”, “previous tab”, “first tab” | Routes known phrases locally. Tab shortcuts need a supported browser in front. |
| “Create folder Ideas” or “Create text file Meeting notes” | Creates a single folder or empty .txt file under Windows Documents in Drive. Existing items are never overwritten. Documents may be synced by Windows. |

Use **Whisper Large v3 Turbo** with Hindi or Auto-detect for mixed speech. English can use the bundled recognizer. The new wake and command aliases operate on transcripts. Recognition accuracy still depends on the speech model, speaker and microphone.

**Assistant** keeps up to 20 queued tasks. Each waits for an explicit start. Review an entry to edit a copy. Run next removes it only after the backend accepts the run or a local reminder is added. Queueing is supported in Preview and Drive outside team mode. The scripted demo previews actions without executing them.

**Conversation memory** is off by default. It keeps up to eight completed dashboard or wake Drive exchanges and counts up to 20 app executable names on this Windows account. Only exchanges for the selected model and endpoint appear in the Assistant list. A follow-up can offer content for review. Included content also appears in Run History. Forgetting conversations clears those exchanges and counts. Preferences, queue, and Run History have separate controls.

**Automations** can read a daily briefing or create a dated, empty notes file in Documents. The latter requires Drive. OpenSkydive must be running. A busy session defers the job, and jobs over 30 minutes late skip to the next day. Unschedule them in Assistant. Neither automation runs an arbitrary prompt or injects keys.

In **Mission Control → Routines**, add a routine and select **Demonstrate app switches**. Switch between supported apps for up to one minute. The recorder samples known foreground app names twice per second, keeping up to 12 steps. It does not record typing, clicks, screenshots or document contents. Review and edit the steps before saving. Export one routine as JSON or import one to review. A saved routine can run by voice, so check shared instructions carefully.

## Windows acceptance run

Run the desktop suite and build on Windows with the bundled speech runtimes. Use the installed build for the field test. This check is separate from the accelerated Vitest simulation.

1. Record the commit, Windows build, CPU, headset or mic, recognizer, language and provider. Start a fresh app session. Choose Do it for me with a non-demo provider, enable wake listening and spoken replies, and minimize to the tray. Record the start time.
2. Spend 30–60 minutes in a browser, Notepad and Explorer. Every minute speak one command. Rotate safe app launches, tab changes, local scroll and navigation. Include silence, background voices and a fan. Record expected and actual outcomes separately, including missed commands, unintended actions, duplicates and manual restarts.
3. Try English, Hindi and Hinglish, with at least ten trials each. Try a 400 ms pause in a longer phrase. Change focus mid-command and verify that no shortcut reaches the wrong window. A redirect or unavailable browser address bar can cause an unverified navigation. Check the destination before retrying.
4. Interrupt a long reply with “Hey Jarvis, stop speaking” using the configured name. Confirm that playback stops, the mic stays on and no command from the reply executes. Disconnect and reconnect the microphone, then suspend and resume Windows. Record time to the first successful command after each fault. Check permission denial and tray Stop stay stopped.
5. At the end, use **Voice & Hotkey → Copy timings**. The report contains only counters and milliseconds. It counts received 20 ms frames, retries, accepted wake runs and observed first local steps. The p95 covers up to 50 most recent successful first local steps, from estimated speech end through recognition, IPC and step acknowledgement. It may include window verification. It excludes microphone buffering, missed utterances, planner actions, previews and display repaint. Compare with a screen and mic recording for actual visible response. Avoid capturing private information.
6. Separately, queue two tasks, interrupt a multi-step Drive task and restart. Confirm the queue survives, nothing replays automatically, and Continue rechecks the original model, endpoint and current screen. Check that an automation runs once in the tray and an imported routine requires review.

| Session result | Record |
|---|---|
| Start, end, received audio seconds | |
| Attempted, correct, missed and duplicate commands per language | |
| Wrong-window input or unintended actions | |
| Cold and warm latency, sample count and p95 | |
| Retries, recovery times and dashboard interventions | |
| Interruption, restart, privacy and tray stop checks | |

Target a warm simple-command p95 under 1,000 ms with no manual listening restarts, wrong-window input, duplicates or unintended actions. Report failures alongside latency. A successful simulated hour or cross-compile alone cannot establish Windows reliability.
