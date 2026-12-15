# Live voice for Windows

This patch targets the design/windows-task-preview branch of sumitttt4/openskydive.
Run git apply --check OpenSkydive-Live.patch and git apply OpenSkydive-Live.patch in the repo root.
The new manual Windows workflow builds and tests without releasing an installer.

## Setup

Use a non-demo vision provider. Install the speech runtime and model or configure the speech API.
Choose Target App, refresh windows, select a non-sensitive, non-elevated window and start Live.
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
- Optional Gemini Live uses a separate session-only Gemini API key. Audio goes to Gemini
  and changed screen regions are sampled up to once per second. Images can include
  covering windows and notifications. Only use with content you intend to share.
  Spoken questions use Gemini. Actions still use the speech recognizer and chosen task planner.
  With speech BYOK, utterances also go to the configured speech provider.
  Use headphones. The voice input does not authenticate the speaker.

## Windows test and timing protocol

Run npm ci, npm test, npm run build and cargo test --manifest-path src-tauri/Cargo.toml
from apps/desktop with the bundled runtimes installed. Start npm run tauri dev.
Test with a disposable document and no sensitive information on screen.

1. Verify the capsule, mic permission rejection, missing model warning and Start/End behavior.
2. Move the caret in a multiline document with 20 individual direction commands.
   Compare recognized commands with actual caret moves. Record errors and dropped commands.
   The panel reports estimated speech-end to IPC completion including 200 ms of silence,
   and the 95th percentile of the most recent 20 successful navigation requests.
   This excludes device buffering and app repaint. Task timing measures launch only.
3. Switch apps mid-utterance and while waiting for a model. Check that no keys land
   in the new app. Try holding Control, opening a sensitive app and double Escape.
4. Try a multi-step task, interrupt with “instead”, decline an approval and check history.
5. With an API key, ask about a changing test document and interrupt the spoken response.
   Verify audio stops on focus loss, socket closure, dashboard close and double Escape.
6. Record the screen with mic audio to measure actual visible response times. Compare
   the same machine, recognizer and provider under cold and warm conditions.
   The recognizer still processes utterances individually. External CLI startup,
   provider round trips and recognition errors can limit rapid-fire commands.
