# OpenSkydive 0.3 development build

Use a disposable Windows x64 environment with sample documents. Respect Windows and browser blocks. This development build shares app identity and storage with 0.2. Use a separate VM or user profile. Do not upgrade your regular installation for this test.

## First session

1. Open **Assistant** from the sidebar or tray. Type “Remind me in ten seconds to stretch” and choose **Set reminder**. Check the banner, Done, Snooze, daily repeat and removal. Reminders need a running dashboard. They can appear late if the WebView is suspended. No desktop actions run on a schedule.
2. Save a writing preference. Switch models and verify the note changes. Add the preference to a draft explicitly and review the text. Changing providers after composing a draft does not erase it. Clear the draft before changing who should receive it.
3. Enable activity logging. Run the scripted demo in Dry-Run. Check the action filter, duration, run IDs and Clear activity. The optional rate is your estimate per minute of elapsed run time. It cannot reproduce provider invoices.
4. Restart. Preferences, reminders and up to 500 activity events are encrypted locally using a key protected by Windows Credential Manager. Pausing prevents new activity entries and hides saved preferences. Run History, user-created reminders and provider records are separate. Clear History also removes activity. Remove saved preferences and reminders separately.
5. In Target App, choose a test window and installed local speech model. Under Live voice select the built-in recognizer, turn off cloud audio sharing and enable “Hey Skydive”. Start Live and focus the selected window. Try “left” and then “Hey Skydive, left”. Only the second should act. This is an in-session local phrase filter. No microphone listener runs before Start Live. AI tasks can still share screenshots and task text.
6. Set a one-minute idle timeout. Try “Hey Skydive, remind me in five minutes to stretch”. Say “stop task” and check Live stays on. Say “stop” to end. Check the tray stop command and timeout separately. Confirm microphone use ends. Spoken readback requires an installed voice. Use headphones.
7. On a signed candidate with test accounts, run three plans using a supported CLI. Cancel one and confirm the other two can finish. Verify no desktop task starts automatically. Review output in Mission Control. Provider calls can incur charges even after cancellation. The tray stop command ends Live and foreground automation. Cancel background plans separately.
8. In Safety & Hooks enable Windows Hello. Cancel verification on a flagged test action and ensure it does not execute. Approve a fresh action and verify the approval cannot be replayed. This setting adds a prompt to flagged actions only. It does not secure the Windows account or replace access control.
9. On test data switch between fields while the agent types. Try scrolling during pointer movement. Input should stop, including during drags. Typing should stop if UI Automation cannot confirm a non-password field. Report unwanted input or a held mouse button before release.

## Scope

The desktop app manages only its own CLI plans. Third-party terminal sessions remain outside its control. The Android Joyride project inspired the tray shortcut and visible sharing indicator. No Android accessibility service, account transfer or screen relay is included.

## Local standby outside Live

In the sidebar select **Hey Skydive · standby** with a downloaded local model and cloud speech disabled. This optional 15-minute English listening session processes speech clips locally, including clips without the wake phrase. It can consume CPU. Say “Hey Skydive, open Notepad” in one phrase. The session should end and place the words in a draft without executing them. The hotkey and Speak button remain available. Stop using the sidebar, “stop listening”, closing the dashboard or the tray stop item. Verify on your hardware whether minimized WebView audio continues.

During a local spoken Live reply, sustained speech can interrupt playback. Pause briefly before giving the next command. Overlapping speech is discarded. Test with headphones and check that speaker echo never triggers input.
