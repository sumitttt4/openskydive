import {catalog,workflowPath} from "./catalog";
export const origin="https://openskydive.live";
export const posts=[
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
  download:["OpenSkydive for Windows","Download the Windows x64 installer directly from openskydive.live, or build from source.",[
    ["Verify the installer","Compare the downloaded file against the published SHA-256 checksums. Until a trusted Windows code-signing certificate is configured, browsers and Windows SmartScreen may show an unknown publisher warning; if your browser flags the .exe, you can also use the standard .msi installer or verify the hash and build from source."],
    ["Start offline","Launch Mission Control and select the scripted demo in Dry-Run. You can explore the controls before connecting a model."]]],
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
    ["Cloud · OpenAI, Gemini and Claude","Choose the provider and enter its API key and supported vision model ID. Cloud requests can include screen content and incur charges. OpenAI API billing is separate from ChatGPT plan access."],
    ["OpenRouter and custom servers","Use a model that supports images and streaming chat completions. Confirm the destination before entering a key. For OpenRouter, check the model’s upstream provider as well."],
    ["In development · ChatGPT sign-in","Browser sign-in for eligible ChatGPT plans is being tested. Windows verification is pending. Use the connection options available in your installed version."]]],
  privacy:["Privacy and screen data","Understand what the desktop app reads and where the information goes.",[
    ["Screen content","The agent can read screenshots and Windows controls. A hosted model can receive your request and visible screen content even in Dry-Run. Hide unrelated windows before starting."],
    ["Local records","The app can keep settings, task history and screenshots on this PC. Review those records before sharing a device or a diagnostic report. The current desktop source stores the default manual API key in local SQLite."],
    ["Website requests","The website contacts GitHub to fetch public star counts and release information. Workflow edits happen in the browser and download as JSON. Suggestions open GitHub, where submitted issues can be public."]]],
  security:["Control and permissions","Review what the assistant can do before giving it control of your desktop.",[
    ["Preview first","Dry-Run shows proposed actions. Drive can move the pointer, click and type. Some sensitive actions ask for approval. Stay present and press Esc twice quickly to stop a run."],
    ["Review shared workflows","Read each imported prompt before running it. Close password managers and private documents. Treat instructions on unfamiliar websites as untrusted."],
    ["Reporting problems","For ordinary bugs, include the app version and steps to reproduce in a GitHub issue. Remove keys, personal details and screenshots of private content. For security issues, check the repository Security tab for private reporting options before sharing details."]]],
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
