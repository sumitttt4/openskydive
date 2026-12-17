# Live voice for Windows

## Setup

Use a non-demo vision provider. Install the speech runtime and model or configure the speech API.
Choose Control one window, refresh windows, select a non-sensitive, non-elevated window and start Live.
Focus that window. The Windows default microphone stays open until Live ends. Audio processing
pauses when another window is focused. Focus polling is periodic, so allow a brief delay.
Switching away from the console, closing the dashboard or changing the target ends Live.

- Say left, right, up, down, page up or scroll down. Scrolling uses page keys.
- Say “task draft a reply” for a planned action. The planner uses existing approval rules.
- Say “instead, shorten the draft” to cancel pending work and start a new task.
  Completed actions cannot be undone. Up to three previous requests are included in each
  subsequent task prompt and in saved task history. End Live to reset this context.
- Say “stop” or use End Live. Double Escape is independent of speech recognition.
  During spoken playback, use double Escape since local recognition is muted to avoid echoes.
- Optional Gemini Live or OpenAI Realtime uses a separate session-only Gemini API key. Audio goes to your selected provider
  and changed screen regions are sampled up to 2.5 times per second during speech. Images can include
  covering windows and notifications. Only use with content you intend to share.
  Spoken questions use the selected Live provider. Actions still use the speech recognizer and chosen task planner.
  With speech BYOK, utterances also go to the configured speech provider.
  Use headphones. The voice input does not authenticate the speaker.

## Windows test and timing protocol

Run npm ci, npm test, npm run build and cargo test --manifest-path src-tauri/Cargo.toml
from apps/desktop with the bundled runtimes installed. Start npm run tauri dev.
Test with a disposable document and no sensitive information on screen.

1. Verify the capsule, mic permission rejection, missing model warning and Start/End behavior.
2. Move the caret in a multiline document with 20 individual direction commands.
   Compare recognized commands with actual caret moves. Record errors and dropped commands.
   The panel reports estimated speech-end to IPC completion including the end-of-speech wait,
   and the 95th percentile of the most recent 20 successful navigation requests.
   The local clip detector waits 500 ms for natural pauses or 120 ms in rapid arrow mode.
   After a clear voice peak it can also close on 800 ms of lower steady noise.
   Test a phrase with a 400 ms pause and repeat beside a fan. Verify one command each.
   This excludes device buffering and app repaint. Task timing measures launch only.
3. Switch apps mid-utterance and while waiting for a model. Check that no keys land
   in the new app. Try holding Control, opening a sensitive app and double Escape.
4. Try a multi-step task, interrupt with “instead”, decline an approval and check history.
5. With an API key, ask about a changing test document and interrupt the spoken response.
   Verify audio stops on focus loss, socket closure, dashboard close and double Escape.
6. Record the screen with mic audio to measure actual visible response times. Compare
   the same machine, recognizer and provider under cold and warm conditions.
   The default recognizer processes utterances individually. External CLI startup,
   provider round trips and recognition errors can limit rapid-fire commands.

## Companion and streaming options

Select a vision provider, choose Target App and expand Companion. Choose one of six
characters, shuffle, or upload a single PNG, JPEG or WebP under 8 MB. The app stores
a 192-pixel crop locally and moves it with the companion. This does not generate facial
animation. Exported skin JSON contains only a preset number, color and size. Import
a shared JSON file to apply it. Remove photo deletes the saved crop.

The default speech path uses the configured recognizer. Streaming is optional.
For Vosk, run a trusted Vosk WebSocket server bound to 127.0.0.1:2700 with an English
model loaded. For Deepgram, enter a session key. Both receive 16 kHz mono audio
when focused. Only final transcripts can trigger input. Partial results are displayed
in the overlay. A disconnect retries twice without replaying old audio. Keep recognition
and conversation credentials separate. Cloud audio, images and tokens can incur costs.

“Hey Skydive” is an optional command prefix, not an offline microphone switch.
Stop commands bypass it. The direct instruction setting routes common verbs to the
planner. An optional second account handles short single-step instructions. Navigation
keys bypass both planners. Only enable writing preferences if you want them included
in prompts and history. The read-back option needs a local English speech synthesis voice.

Up to five explicitly selected windows can share one conversation. Change focus between
tasks to switch. Planner request history resets on a window switch. The cloud conversation
can retain prior screen information. Start a fresh session to separate contexts.
Gemini can suggest a task when enabled. Inspect the proposal, approve it, then return
to its original window within 30 seconds. A suggestion is never a raw input event.
OpenAI Realtime uses a separately billed API key, not ChatGPT subscription sign-in.
The dashboard checks GitHub for new versions when enabled. Installation remains manual.
