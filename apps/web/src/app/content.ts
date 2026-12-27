import {catalog,workflowPath} from "./catalog";
export const origin="https://openskydive.live";
export const posts=[
  {
    "slug": "best-open-source-skydive-alternative-windows",
    "category": "Windows guide",
    "title": "What’s the best open-source Skydive alternative for Windows?",
    "intro": "Try this test before you choose a voice assistant. Ask it to find a setting on your screen, then see whether it can show you where to click and leave the decision to you.",
    "sections": [
      [
        "Start with a task you’d rather do yourself",
        "Suppose you’re sharing your screen in a meeting and need to turn on live captions. You know what you want, but the button has moved again. You could ask an assistant to take over. You might prefer a pointer and one sentence. That second option is why we built Guide in OpenSkydive."
      ],
      [
        "When OpenSkydive is a good fit",
        "We build OpenSkydive, so here’s our bias. We want a Windows assistant that lets you choose a model and decide how much control to hand over on each task. If those are your priorities, put it on your shortlist. If you only want to dictate text, try Windows voice typing with Win + H first. It takes a few seconds to find out whether you need anything more."
      ],
      [
        "Try Guide with a document you can throw away",
        "In the Windows beta, open a sample document in Notepad. Connect a vision model, choose Guide in Mission Control and select the Notepad window. Say or type “Where can I turn on word wrap?” Choose Show me, then return to Notepad. Guide can point to the next control or give a written hint. You make the click. If the menu changes, ask for the next step."
      ],
      [
        "Compare that with a preview",
        "Now open a blank tab and try “Draft three things to check before a video call. Leave this tab unsaved.” Dry-Run previews the proposed mouse and keyboard actions. Check which window the assistant chose and whether it respected the stopping point. If you decide to run the task in Target App, stay with it. A new run can produce a different plan. Press Esc twice quickly to stop."
      ],
      [
        "Decide what can leave your PC",
        "A local microphone model handles transcription. The model that plans your task is a separate choice. Pick a hosted vision model and screenshots may leave your PC even in Dry-Run. For a local setup, use local speech recognition and a compatible vision model running on your own PC through Ollama or LM Studio. Test both with a sample document before opening anything confidential."
      ],
      [
        "Check what your subscription covers",
        "The Windows beta can use a ChatGPT sign-in through an installed Codex CLI. Codex usage limits apply. An OpenAI API key uses separate billing. Claude Code opens in its own terminal, and automated Claude tasks in OpenSkydive use API billing. Check the connection you selected before starting a long task."
      ],
      [
        "How we’d choose",
        "Repeat the same request three times with each assistant you’re considering. Count wrong-window selections, extra clicks and times you had to take over. Then try stopping it halfway through. For a tool that can type into your apps, a predictable stop matters at least as much as a fast start."
      ],
      [
        "Where to start",
        "The interactive demo on our homepage runs in your browser and cannot control your PC. The workflow library has eight prompts you can adapt. Guide and the subscription connections described here are Windows beta features. Check the download page for a verified installer and the features available in your build."
      ]
    ]
  },
  {slug:"first-windows-workflow",category:"Tutorial",title:"Turn a blank Notepad window into a launch checklist",intro:"Use a small, reversible task to see how OpenSkydive reads a window, proposes actions and handles a change of focus.",sections:[
    ["Start with an empty document","Open a new Notepad tab and keep it visible. Close anything private on your screen. In Mission Control, choose a connected vision model. The scripted demo is useful for learning the controls, but it won’t read the contents of Notepad."],
    ["Give the task a stopping point","Try this prompt in Dry-Run. “In the blank Notepad tab, write three checklist items for testing a Windows installer. Leave the file unsaved. Stop if the document already contains text.” Specifying the app, the expected result and the stopping point makes the proposal easier to review."],
    ["Read the proposed action","Look for the intended window and the text the assistant wants to enter. If it targets another window or proposes saving the file, stop. Bring Notepad back to the front and repeat the preview."],
    ["Check the result yourself","When you’re comfortable, use Drive with the same prompt. A fresh run may produce different actions. Stay at the keyboard and press Esc twice quickly if the window changes unexpectedly. Success means three useful lines, an unsaved tab and no changes elsewhere."]
  ]},
  {slug:"local-or-cloud",category:"Model guide",title:"Local or cloud? Choose a model for your screen",intro:"A screenshot can contain more than the task you gave the assistant. Here’s how to choose a provider before you share one.",sections:[
    ["Decide what can leave your PC","Imagine asking for a summary of a chart while a customer inbox sits beside it. The inbox is irrelevant to the request, but its contents may still appear in a screenshot. Hide unrelated windows and disable notification previews before you start."],
    ["Try a local model first","If screen content needs to stay on your machine, choose a vision model hosted locally in Ollama or LM Studio. Verify that the server is running on this PC and that the model runs locally. A local endpoint can also forward requests elsewhere."],
    ["Compare with a harmless sample","Make a chart with fictional values and ask for the highest value and its label. Use the same chart and prompt for each model. Compare correctness, waiting time and whether the answer admits uncertainty when labels are cropped."],
    ["Choose a default","If you use a hosted model, review its data handling and costs. Dry-Run prevents desktop actions, but a cloud model still needs the screen input. Repeat the comparison when you change models or display scaling."]
  ]},
  {slug:"better-workflow-prompts",category:"Field notes",title:"Write a workflow you can trust twice",intro:"A reusable prompt needs to explain what to do when the screen looks different the next time.",sections:[
    ["Name the starting state","“Find the installation steps” leaves the assistant guessing which app and document to use. Start with “In the current browser tab, use Find to locate the word installation.” This removes the need for a new search or a page change."],
    ["Describe the finish line","Add “Stop after highlighting the first match. If there’s no match, report that and stop. Don’t follow any links.” The expected result is now something you can check at a glance."],
    ["Test the exception","Preview the prompt on a page containing the word, then on a page without it. If the model suggests a web search on the second page, revise the prompt. Never rely on wording alone to restrict a sensitive action."],
    ["Keep a portable copy","Open Find a section in the workflow library. Edit the prompt and choose Copy prompt to paste it into Mission Control. For a backup, open Advanced export and download the JSON. Remove private URLs, account names and document contents before sharing a copy."]
  ]}
];
export const pages:Record<string,[string,string,string[][]]>={
  download:["Download OpenSkydive","For Windows 10 and 11 (x64), choose the setup EXE, or the MSI for managed devices. You only need one. For Android, install the APK.",[
    ["Verify the installer","Compare the downloaded file against the published SHA-256 checksums. Check the publisher in Windows before running it. Stable builds require a valid publisher signature. Unsigned previews are for isolated testing only. Never bypass a browser or Windows block."],
    ["Start offline","Launch Mission Control and select the scripted demo in Dry-Run. You can explore the controls before connecting a model."]]],
  "windows-062":["What’s new in OpenSkydive 0.6.2","The Windows preview adds hands-free control from the system tray, earlier app launches and a way to continue interrupted tasks.",[
    ["Talk from another app","Choose a local speech model, then turn on Keep listening in Mission Control. You can change the name under Voice & Hotkey. Closing the window leaves OpenSkydive running in the tray. Start every new task with “Hey Skydive” or your chosen wake phrase. Anyone nearby can use it."],
    ["Start opening an app while you speak","Select Do it for me and try “Hey Skydive, open Chrome and search for weekend trains.” With a fast local model, Chrome can start opening before you finish. Use Speak if you want to review a draft first."],
    ["Change course","During a supported task, say “Hey Skydive, instead use blue.” Say “Hey Skydive, stop task” to cancel the work while keeping the mic available. Voice corrections cannot approve a protected step."],
    ["Continue after an interruption","For eligible Do it for me tasks, say “Hey Skydive, continue” or choose Continue task in Run History. Use the original model and provider. OpenSkydive restores the goal, recent steps and notes, then checks the screen again. Check the last action before continuing, especially if it might already have sent something."],
    ["Turn off the microphone","Say “Hey Skydive, stop listening,” choose Stop standby mic or use the tray’s Stop command. The tray command also ends Live and stops the current desktop task. Listening pauses during spoken replies to avoid hearing itself."]]],
  "windows-04":["What’s new in OpenSkydive 0.4","A faster, calmer Windows agent. These features are in the 0.4 build and may be missing from earlier downloads.",[
    ["Say it once","When your request already says post, send, reply or share, OpenSkydive presses that one button without asking again. Payments, deletes and account changes still ask every time. Anything else it was not told to do still needs your approval."],
    ["Fewer, quicker approvals","Approvals appear in the pill next to the task. Read the step and choose Allow or Deny. The prompt stays open briefly so a stray click cannot approve it."],
    ["Faster typing","Text is typed in short batches instead of one key at a time. Typing still stops when you move the mouse, press a key or switch fields."],
    ["Natural talk-back voices","Open Voice and download a free voice such as Amy, Ryan or Priyamvada. Voices run on your PC with no account or cloud audio. Each voice is about 60 MB and is checked against a published checksum. Windows voices remain the fallback."],
    ["A cleaner app","Mission Control, onboarding and the task pill were redesigned with one typeface, clearer icons and a live orb that shows listening, thinking and acting."]]],
  "windows-03":["What’s new in OpenSkydive 0.3","Windows testing preview. These features are in the 0.3 build and may be missing from earlier downloads.",[
    ["Speak without opening a task","With a local speech model selected, turn on standby in the sidebar. Say “Hey Skydive, open Notepad” in one phrase. Check the draft before you run it. Standby listens locally for up to 15 minutes and processes clips even when the wake phrase is absent. To leave it on and run what you say without a draft, turn on Keep listening for “Hey Skydive” in Voice & hotkey."],
    ["Run several steps with one phrase","Say or type “When I say good morning, open Outlook then Google Calendar”. From then on, “good morning” runs those steps. Steps that only open an app or site run without your AI. Edit routines in Mission Control."],
    ["Set a reminder","In Assistant, enter “Remind me in five minutes to stretch”. Choose Set reminder. You can snooze, repeat daily or remove it. Keep OpenSkydive running. If Windows suspends the app, a reminder can appear late."],
    ["Plan three tasks at once","Use Codex, Claude Code, OpenCode or an ACP agent to request separate plans. Review each plan before sending it to Mission Control. Only one task controls the desktop at a time. Provider usage limits and charges apply."],
    ["Choose what to remember","Assistant encrypts your preferences, reminders and optional activity log on this PC. Preferences are scoped to a model and endpoint. Adding them to a draft can share them with the selected provider and save them in Run History."],
    ["Review an action with Windows Hello","Enable the extra check under Safety & privacy. Windows asks for a PIN or biometric when you approve a flagged action. A successful approval applies to that step once. Stay present throughout a run."],
    ["Stop a session","Use the tray menu to stop standby, Live and the foreground task. Stop background plans separately in Assistant. During Live, “stop task” interrupts the current task and “stop” ends the session."]]],
  docs:["Documentation","Start with the offline demo, then connect a model and try your first workflow.",[]],
  "docs/getting-started":["Your first five minutes","You can try the interface without sharing a screenshot with a cloud provider.",[
    ["01  Open Mission Control","Install the Windows app and choose demo:scripted in Dry-Run. Start a task and inspect the sample click. This example is scripted and won’t act on your request."],
    ["02  Connect a vision model","Choose a provider in model settings. For a local server, start the server and load a model that accepts images. For a hosted provider, check its billing and data settings first."],
    ["03  Preview a real request","Open a blank Notepad tab. Ask for a short meeting outline and specify that the document must stay unsaved. Check the proposed target in Dry-Run."],
    ["04  Stay in control","Only switch to Drive if you want the app to click and type. Watch the run and press Esc twice quickly to stop it. Inspect the result before saving."]]],
  providers:["Use the AI you already have.","Choose a local model, connect an API or use a supported subscription. The options below depend on your installed Windows build.",[
    ["Windows beta · ChatGPT via Codex","Install the native Codex CLI and open Providers → ChatGPT via Codex. Sign in through Codex, return to the app and test the connection. Screenshots go to Codex during tasks. Your plan limits apply. Choose ChatGPT separately for direct browser sign-in."],
    ["Windows beta · ACP agents","Sign in to your installed OpenCode, Cursor, Antigravity or Devin CLI. Choose Local ACP agent and test the connection. These agents receive task text and visible control labels. Their model access, permissions and charges apply."],
    ["Local · Ollama and LM Studio","Start the local server, load an image-capable model and use its exact model ID. Default endpoints are http://localhost:11434/v1 for Ollama and http://localhost:1234/v1 for LM Studio. Check the server address if discovery fails."],
    ["Cloud · Gemini, OpenAI and Claude","Connect Gemini using a Google AI Studio API key with built-in model discovery (Flash models are recommended for fast desktop turns), or connect OpenAI and Anthropic API keys. Cloud requests can include screen content and incur separate API usage billing from consumer chat subscriptions."],
    ["OpenRouter and custom servers","Use a model that supports images and streaming chat completions. Confirm the destination before entering a key. For OpenRouter, check the model’s upstream provider as well."],
    ["In development · ChatGPT sign-in","Browser sign-in for eligible ChatGPT plans is being tested. Windows verification is pending. Use the connection options available in your installed version."]]],
  privacy:["What OpenSkydive can access","Your choice of mode, speech engine and AI provider determines what leaves your Windows PC. Start with the scripted demo and a blank window.",[
    ["Screen and window titles","The window picker reads open window titles. Desktop tasks can capture the screen and read Windows UI controls. Guide and Target App use a selected window for task screenshots. Anything visible inside it, including notifications or private messages, may appear in an image. In a browser, the text visible on the page is sent with it, with keys and card numbers masked."],
    ["What your AI receives","Predictable local commands (such as opening installed apps, scrolling, switching tabs, or opening a named site) can run locally without calling a cloud model. When AI planning runs, hosted models (such as ChatGPT, Gemini via Google AI Studio, OpenAI, Anthropic, or OpenRouter) can receive your task, selected context, screen images and control text. Dry-Run previews actions but can still send this data. Guide can send the selected window even though it does not click or type. Check each provider’s retention policy. Installed agents can also use their own online services."],
    ["Microphone and system sound","Microphone tests, dictation and Live use microphone input. Live keeps listening between commands until you end it. Meeting capture can include sound playing on your PC. Get permission from participants first. Local speech models process audio on the PC. A configured speech API can receive audio clips. A transcript used as a task can still go to your AI provider."],
    ["Keyboard, mouse and clipboard","Windows shortcuts and pause controls listen for input. Drive can click, type and use shortcuts. Dictation can use the clipboard to paste text. Windows clipboard history or sync may keep copies. Close sensitive windows and supervise tasks. Press Esc twice quickly to stop a run and end Live separately."],
    ["Files and accounts","The app reads workflows you import, writes local settings and downloads verified local speech models from Hugging Face (checked for HTTPS host, non-HTML payload, size, and checksum). Desktop actions can reach files through open apps. Installed agents have their own permissions. Settings containing manual AI or speech API keys are encrypted in local SQLite using a key held by Windows Credential Manager. That protection does not cover all local records."],
    ["What stays on this PC","Run History can contain task text and results. Optional before-run screenshots are stored unencrypted in local WebView storage. Use Run History → Clear History to remove runs and saved screenshots. This does not erase separate transcripts, meeting notes, exports, clipboard history or copies held by providers."],
    ["Hands-free listening and recovery in 0.6.2","Keep listening is optional. The microphone stays active in the system tray, and a local model processes speech to detect the wake phrase. Anyone nearby can issue a command. Stop the mic from the dashboard or tray. For eligible interrupted tasks, encrypted recovery data on this PC includes the goal, recent action labels, notes and app name. Continuing can share this context with the original provider. Clear History removes saved progress."],
    ["Assistant data in 0.3","Standby processes microphone clips locally for up to 15 minutes, including speech without the wake phrase. If you turn on Keep listening for “Hey Skydive”, there is no time limit: the microphone stays on while OpenSkydive is open. Assistant preferences, reminders and the optional 500-event log are encrypted separately on this PC. The activity log excludes typed text and screenshots. Pause hides preferences and pauses logging. It does not stop reminders or clear Run History. Delete saved preferences and reminders in Assistant."],
    ["Website and downloads","This site runs on Cloudflare with request logging and tracing enabled. Network requests can expose IP address, requested URL and browser information. GitHub supplies release information, downloads and star counts. Workflow edits happen in the browser. Review any text you submit to GitHub because public issues are visible to others."]]],
  security:["Control and permissions","Review what the assistant can do before giving it control of your desktop.",[
    ["Check the installer","Use the Windows download page. Check the file’s Digital Signatures tab and compare its SHA-256 hash with the release checksums. A checksum alone cannot identify the publisher. If the signature is missing or Windows blocks installation, stop and check the release."],
    ["Preview first","Dry-Run shows proposed actions. Drive can move the pointer, click and type. Some sensitive actions ask for approval. Stay present and press Esc twice quickly to stop a run."],
    ["Review shared workflows","Read each imported prompt before running it. Close password managers and private documents. Treat instructions on unfamiliar websites as untrusted."],
    ["Reporting problems","For ordinary bugs, include the app version and steps to reproduce in a GitHub issue. Remove keys, personal details and screenshots of private content. For security issues, check the repository Security tab for private reporting options before sharing details."]]],
  terms:["Terms of use","OpenSkydive is open-source software licensed under Apache 2.0. Review these terms before running desktop automation.",[
    ["Open-source license and no warranty","OpenSkydive is provided as-is under the Apache License, Version 2.0, without warranties or guarantees of any kind. You are responsible for reviewing actions and backups on your Windows PC before enabling desktop control."],
    ["Supervision and desktop control","Because OpenSkydive can click, type, launch apps, and interact with open windows when you enable Control one window or Control desktop, stay present during active runs, review confirmation prompts carefully, and use double-Esc or Stop whenever behavior looks unexpected."],
    ["Third-party AI providers and billing","OpenSkydive does not sell AI credits. Connecting ChatGPT, Google AI Studio (Gemini), OpenAI API, Anthropic, OpenRouter, or installed CLI/ACP agents is governed by each provider’s own terms, privacy policy, rate limits, and billing. API keys (such as Google AI Studio or OpenAI API) are billed separately from consumer chat subscriptions."],
    ["Unsigned preview builds","Unsigned beta installers are provided solely for isolated testing on disposable machines without private documents. Do not bypass Microsoft Defender or Windows SmartScreen warnings. Wait for a signed stable release for everyday production use."],
    ["Safe and lawful use","Do not use OpenSkydive to bypass security controls, automate unauthorized access to systems or accounts, or violate applicable laws or third-party service terms."]]],
  workflows:["Workflow library","Edit a task and take it into Mission Control.",[]],
  blog:["Field notes","Short guides to desktop automation, model choice and everyday workflows.",[]]
};
for(const [,title,task,start,result] of catalog){
  pages[workflowPath(title)]=[title,task,[
    ["Before you start",start],
    ["Try it in Mission Control","Choose Try in OpenSkydive or paste your edited prompt into Mission Control. Choose a vision model and preview in Dry-Run. Hosted models can receive screenshots. Only use Drive if you want desktop actions."],
    ["Expected result",result]
  ]];
}
export const routes=[...Object.keys(pages),...posts.map(p=>"blog/"+p.slug)];
