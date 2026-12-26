# OpenSkydive for Android

Tell your phone what to do. OpenSkydive looks at the screen, then taps, swipes and types for you.

It uses the AI you choose: Google Gemini (free key), OpenAI, OpenRouter, Claude, or any
OpenAI-compatible server such as Ollama on your PC.

## Use it

1. Install the APK. It needs Android 11 or later.
2. Open OpenSkydive and choose your AI. Paste the key.
3. Tap **Turn on phone control**, open **Installed apps → OpenSkydive**, and turn it on.
4. Allow the microphone, then tap **Speak** and say the task, or type it and tap **Run**.

A pill at the top of the screen shows each step. Tap **Stop** on it at any time.
Buttons like Send, Post, Delete and Pay wait for **Allow** unless your request already asked
for that action ("post this on X" counts as asking to post).

To start from anywhere, add the **Speak to OpenSkydive** tile to Quick Settings.

## Privacy

During a task, a screenshot and the list of on-screen controls go to the AI you chose.
Password fields are never read or typed into. API keys, tokens and card numbers
in readable screen text are masked before anything is sent. A run stops on password managers, banks and payment pages. Your key stays on the phone.

## Build

Use JDK 17 or later and the Android SDK (platform 36).

```bash
./gradlew testDebugUnitTest assembleDebug
```

The APK is at `app/build/outputs/apk/debug/app-debug.apk`.
