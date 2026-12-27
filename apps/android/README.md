# OpenSkydive for Android

Tell your phone what to do. OpenSkydive looks at the screen, then taps, swipes and types for you.

It uses the AI you choose: Google Gemini (free key), OpenAI, OpenRouter, Claude, or any
OpenAI-compatible server such as Ollama on your PC.

## Use it

1. Install the APK. It needs Android 11 or later.
2. Open OpenSkydive. The strip above the task box shows what is still missing: connect an AI,
   turn on phone control (**Installed apps → OpenSkydive** in Accessibility), allow the microphone.
3. Tap the orb and say the task, or type it and tap **Run**.

A pill at the top of the screen shows each step. Tap **Stop** on it at any time.
Buttons like Send, Post, Delete and Pay wait for **Allow** unless your request already asked
for that action ("post this on X" counts as asking to post).

To start from anywhere, add the **Speak to OpenSkydive** tile to Quick Settings, or turn on
**Listen for "Hey Skydive"** in Settings. **Name to call** lets you use another name.

### Routines

Say or type "When I say good morning, open Mail then Calendar". From then on, "good morning"
runs those steps. Steps that only open an app run at once, without the AI. Edit routines in Settings.

## Privacy

During a task, a screenshot and the list of on-screen controls go to the AI you chose.
Password fields are never read or typed into. API keys, tokens and card numbers
in readable screen text are masked before anything is sent. A run stops on password managers, banks and payment pages. Your key stays on the phone.

"Hey Skydive" is off until you turn it on. While it is on, the microphone stays on whenever the phone
is unlocked, and a notification says so. Speech is recognised on the phone (Android 12 or later).

## Build

Use JDK 17 or later and the Android SDK (platform 36).

```bash
./gradlew testDebugUnitTest assembleDebug
```

The APK is at `app/build/outputs/apk/debug/app-debug.apk`.

### Signing

Phones only update an app signed with the same key. The release key is never in this repository:

- GitHub Actions reads the `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD` secrets.
- A local build reads `signing.properties` (ignored by Git) with `KEYSTORE_FILE` and `KEYSTORE_PASSWORD`.

Without either, the build uses the debug key. To release, run the **Prepare Android release draft**
workflow on `main`, then publish the draft. The website offers the newest published one.

The app uses the Manrope typeface under the SIL Open Font License (`MANROPE-LICENSE.txt`).
