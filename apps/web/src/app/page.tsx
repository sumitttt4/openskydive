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
  // Routines and hidden secrets arrived in 0.5. Say so honestly while an older build is still being offered.
  const has05 = ready && !version.startsWith("0.4");
  const has06 = has05 && !version.startsWith("0.5");
  const windows = (
    <a className="primary" href={ready ? installer : "/download"} download={ready ? exe?.name || true : undefined}>
      <Download size={18} />{ready || !loaded ? "Download for Windows" : "Windows download"}
    </a>
  );
  const note = beta
    ? `Free and open source. Version ${version.replace(" Preview", "")} is an unsigned preview, so Windows may warn you.`
    : "Free and open source, for Windows 10 and 11.";

  return (
    <>
      <section className="skyHero">
        <div className="skyText">
          <h1>Let go of<br />the mouse.</h1>
          <p>Say what you need done. OpenSkydive clicks and types for you in your Windows apps, using the AI you choose.</p>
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
            <p>Hold two keys, or say “Hey Skydive”. Use your own words, or type if you’d rather.</p>
          </li>
          <li>
            <div className="art artClick" aria-hidden><span>Reply</span>
              <svg viewBox="0 0 24 24"><path d="M4 2 20 11.5 12.6 13.4 8.7 20.6Z" /></svg></div>
            <h3>Watch it work</h3>
            <p>It finds the right app, looks at the screen, then clicks and types like you would.</p>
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
              <li>Anything said before “Hey Skydive”.</li>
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
            <p>{has05 ? "Passwords, keys and card numbers it recognizes are hidden first." : "From version 0.5, passwords, keys and card numbers it recognizes are hidden first."} Run a model on your own PC and this stays with you too.</p>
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

      <section className="routine midway">
        <div>
          <h2>Change your mind halfway through</h2>
          <p>Known apps and websites start opening while you’re still talking. If you want something different, press the shortcut and say so. The task waits, then carries on with the change.</p>
          <p>Works when you let it control the desktop.</p>
          <p className="routineNew">{has06 ? "New in version 0.6" : "Coming in version 0.6"}</p>
        </div>
        <div className="talk">
          <p className="said">Open YouTube and search for lo-fi</p>
          <p className="opened"><span>YouTube</span></p>
          <p className="said">Actually, make it jazz</p>
          <p className="reply">Searching for jazz instead.</p>
        </div>
      </section>

      <section className="routine">
        <div>
          <h2>Two words can start your whole morning</h2>
          <p>Teach it once by saying it. Apps and websites open straight away, without using your AI.</p>
          {!has05 && <p className="routineNew">Coming in version 0.5</p>}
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
        <div className="links">{windows}<a className="secondaryBtn" href="/download">All downloads</a>{has06
          ? <a className="secondaryBtn" href={repo + "/blob/main/CHANGELOG.md"}>What’s new in 0.6</a>
          : <a className="secondaryBtn" href="/windows-04">What’s new in 0.4</a>}</div>
        <p className="skyNote">{note}</p>
        <details>
          <summary>Install from the command line</summary>
          <CommandInstall />
          <p><a href={repo + "#local-development-on-windows"}>Build it from source</a></p>
        </details>
      </section>
    </>
  );
}
