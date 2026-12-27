"use client";

import { Download } from "lucide-react";

import { CommandInstall, useRelease } from "./Site";
import { FAQ, Reading } from "./Resources";
import { DemoPlayer } from "../components/DemoPlayer";
import { Parachute } from "../components/Parachute";

const repo = "https://github.com/sumitttt4/openskydive";

const LEVELS = [
  ["Preview only", "See each planned step. Nothing is clicked."],
  ["Show me how", "It points, you click."],
  ["Control one window", "It works only in the window you pick."],
  ["Control desktop", "It works across your apps."],
];

export default function Home() {
  const release = useRelease();
  const { beta, installer, exe, loaded, available, android, version } = release;
  const ready = loaded && available && !!exe;
  const build = version.replace(/ Preview$/, "").replace(/^v/, "");
  const windows = (
    <a className="primary" href={ready ? installer : "/download"} download={ready ? exe?.name || true : undefined}>
      <Download size={18} />{ready && beta ? "Download Windows preview" : "Download for Windows"}
    </a>
  );
  const note = beta
    ? "Windows 10/11 · x64 · Unsigned preview " + build + " for isolated testing."
    : "Free and open source for Windows 10 and 11.";

  return (
    <>
      <section className="skyHero">
        <div className="skyText">
          <a href="/download" className="skyRelease">
            <i aria-hidden="true"/> Windows{ready && " " + version} <span>Downloads →</span>
          </a>
          <h1>Let go of<br />the mouse.</h1>
          <p>Ask OpenSkydive to click and type across your Windows apps. Change the plan by voice, even while it works.</p>
          <div className="links">
            {windows}
            {android
              ? <a className="ghost" href={android.url} download={android.name}><Download size={17} />Download for Android</a>
              : <a className="ghost" href="#demo">Watch it work</a>}
          </div>
          <p className="skyNote">{note}</p>
        </div>
        <Parachute />
      </section>

      <section className="stage" id="demo">
        <h2>Pick something to say</h2>
        <DemoPlayer />
      </section>

      <section className="how" id="features">
        <h2>You talk. It does the clicking.</h2>
        <ol>
          <li>
            <div className="art" aria-hidden><kbd>Alt</kbd><kbd className="space">Space</kbd></div>
            <h3>Say it</h3>
            <p>Hold Alt + Space, type a task, or turn on Keep listening and say “Hey Skydive”.</p>
          </li>
          <li>
            <div className="art artClick" aria-hidden><span>Reply</span>
              <svg viewBox="0 0 24 24"><path d="M4 2 20 11.5 12.6 13.4 8.7 20.6Z" /></svg></div>
            <h3>Watch it work</h3>
            <p>With fast local speech recognition, a known app can start opening while you finish your sentence.</p>
          </li>
          <li>
            <div className="art artAsk" aria-hidden><span>Send this email?</span><b>Approve</b></div>
            <h3>Stay in charge</h3>
            <p>It checks before it sends, buys or deletes something you didn’t ask for. Press <kbd>Esc</kbd> twice to stop.</p>
          </li>
        </ol>
      </section>

      <section className="split" id="privacy">
        <h2>Know what stays and what goes</h2>
        <div className="splitCols">
          <div className="stays">
            <h3>Stays on your PC</h3>
            <ul>
              <li>Your voice. A speech model on your PC turns it into text.</li>
              <li>Wake phrase detection, even while the dashboard is in the tray.</li>
              <li>Simple jobs, like opening an app or a website.</li>
              <li>Your settings, with your AI keys encrypted.</li>
            </ul>
          </div>
          <div className="goes">
            <h3>Goes to the AI you choose</h3>
            <ul>
              <li>What you asked for.</li>
              <li>A picture of the screen or window it’s working in.</li>
              <li>The buttons and text it can see there.</li>
            </ul>
            <p>OpenSkydive masks recognized passwords, keys and card numbers. Close private windows before starting a task.</p>
          </div>
        </div>
        <p className="splitMore">This is the standard setup. If you add an online speech service, it receives your voice. <a href="/privacy">Read the full privacy page</a></p>
      </section>

      <section className="levels">
        <div>
          <h2>Give it as much control as you like</h2>
          <p>Start by watching. Hand over more when you trust it.</p>
        </div>
        <ol>{LEVELS.map(([name, text]) => <li key={name}><h3>{name}</h3><p>{text}</p></li>)}</ol>
      </section>

      <section className="routine midway" id="keep-listening">
        <div>
          <a href="/windows-062" className="routineNew">Windows 0.6.2 · Feature notes →</a>
          <h2>Pick up where you left off.</h2>
          <p>Turn on Keep listening and close the dashboard to the tray. Your wake phrase still works in other apps. Say it again to change a running task.</p>
          <p>If a task stops, say “Hey Skydive, continue” or choose Continue task in Run History. For supported tasks, OpenSkydive restores your goal and checks the screen again.</p>
        </div>
        <div className="talk" aria-label="Example voice commands">
          <p className="said">Hey Skydive, open Notepad and draft a packing list.</p>
          <p className="opened"><span>Notepad</span></p>
          <p className="said">Hey Skydive, instead make it a weekend trip.</p>
          <p className="reply">Updating the packing list for two days.</p>
        </div>
      </section>

      <section className="routine">
        <div>
          <h2>Two words can start your whole morning</h2>
          <p>Teach it once by saying it. Apps and websites open straight away, without using your AI.</p>
        </div>
        <div className="talk">
          <p className="said">When I say good morning, open Outlook, then Google Calendar</p>
          <p className="reply">Saved.</p>
          <p className="said">Good morning</p>
          <p className="opened"><span>Outlook</span><span>Google Calendar</span></p>
        </div>
      </section>

      <section className="free">
        <h2>Free. Bring your own AI.</h2>
        <p>There’s no OpenSkydive plan to buy and no job limit from us. Sign in with ChatGPT, add an API key, or run a model on your own PC. Your AI provider’s own prices and limits apply.</p>
        <div className="links">
          <a href="/providers#codex">ChatGPT</a><a href="/providers#cloud">Gemini</a><a href="/providers#cloud">Claude</a>
          <a href="/providers#cloud">OpenAI</a><a href="/providers#local">Ollama</a><a href="/providers#local">LM Studio</a>
        </div>
      </section>

      <Reading />
      <FAQ />

      <section className="land" id="install">
        <h2>Ready to let go?</h2>
        <div className="links">{windows}<a className="secondaryBtn" href="/download">All downloads</a>
          <a className="secondaryBtn" href="/windows-062">What’s new in 0.6.2</a></div>
        <p className="skyNote">{note}</p>
        <details>
          <summary>Install from the command line</summary>
          <CommandInstall release={release} />
          <p><a href={repo + "#local-development-on-windows"}>Build it from source</a></p>
        </details>
      </section>
    </>
  );
}
