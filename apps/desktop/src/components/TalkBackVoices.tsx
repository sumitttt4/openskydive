import { useEffect, useState } from "react";
import { api, listenEvent, type TalkVoice } from "../tauriApi";
import { replyVoice } from "../replies";
import { Check, Play, Trash2 } from "./icons";

const SAMPLE: Record<string, string> = {
  Hindi: "नमस्ते, मैं आपकी आवाज़ हूँ। आपका काम हो गया।",
  "Spanish (Spain)": "Hola, tu tarea está lista.",
  "Spanish (Mexico)": "Hola, tu tarea está lista.",
  French: "Bonjour, votre tâche est terminée.",
  German: "Hallo, deine Aufgabe ist erledigt.",
  Italian: "Ciao, il tuo compito è finito.",
  "Portuguese (Brazil)": "Olá, sua tarefa está pronta.",
  Polish: "Cześć, twoje zadanie jest gotowe.",
  Vietnamese: "Xin chào, việc của bạn đã xong.",
};
const sample = (v: TalkVoice) => SAMPLE[v.language] ?? `Hi, I'm ${v.name}. Your task is done.`;

/**
 * Picks the voice that reads replies aloud: the built-in Windows voice, or a free
 * natural voice that downloads once (about 61 MB) and then runs on this PC.
 */
export function TalkBackVoices({ disabled = false }: { disabled?: boolean }) {
  const [voices, setVoices] = useState<TalkVoice[]>([]);
  const [chosen, setChosen] = useState<string | null>(() => replyVoice());
  const [busy, setBusy] = useState<string | null>(null);
  const [percent, setPercent] = useState(0);
  const [issue, setIssue] = useState<{ id: string; text: string } | null>(null);

  useEffect(() => {
    void api.listVoices().then(setVoices).catch(() => setVoices([]));
    let off: (() => void) | undefined;
    void listenEvent<{ modelId: string; percent: number }>("models://download-progress", (ev) => {
      if (ev.modelId.startsWith("voice-")) setPercent(ev.percent);
    }).then((f) => { off = f; });
    return () => off?.();
  }, []);

  function choose(id: string | null) {
    setChosen(id);
    if (id) localStorage.setItem("os.replyVoice", id);
    else localStorage.removeItem("os.replyVoice");
  }

  async function download(v: TalkVoice) {
    setIssue(null); setBusy(v.id); setPercent(0);
    try {
      const next = await api.downloadVoice(v.id);
      setVoices(next);
      if (next.find((x) => x.id === v.id)?.installed) {
        choose(v.id);
        void api.speakWith(sample(v), v.id).catch(() => {});
      }
    } catch (e) {
      setIssue({ id: v.id, text: String(e).replace(/^Error:\s*/, "") });
    } finally {
      setBusy(null);
    }
  }

  async function remove(v: TalkVoice) {
    setVoices(await api.deleteVoice(v.id));
    if (chosen === v.id) choose(null);
  }

  const runtimeMissing = voices.length > 0 && !voices[0].runtimeReady;

  return (
    <section className="setGroup" aria-labelledby="talk-voices">
      <h2 id="talk-voices">Talk-back voice</h2>
      <p className="cardHelp">Free natural voices that run on this PC. Nothing you hear is sent anywhere. Your AI answers in the language you speak, so pick a voice that matches.</p>
      <div role="radiogroup" aria-label="Talk-back voice">
        <div className="modelRow" data-active={chosen === null}>
          <div>
            <strong className="voiceName">Windows voice</strong>
            <p className="voiceInfo">Built in. Works right away.</p>
          </div>
          <button type="button" role="radio" aria-checked={chosen === null} className={chosen === null ? "osAction" : "osLink"}
            disabled={disabled} onClick={() => choose(null)}>
            {chosen === null ? <><Check /> In use</> : "Use"}
          </button>
        </div>
        {voices.map((v) => (
          <div key={v.id} className="modelRow" data-active={chosen === v.id}>
            <div>
              <strong className="voiceName">{v.name} <span>{v.language}</span></strong>
              <p className="voiceInfo">{v.description} {v.diskSizeMb} MB.</p>
              {busy === v.id && (
                <div className="voiceBar" role="progressbar" aria-label={`Downloading ${v.name}`} aria-valuenow={Math.round(percent)}>
                  <span style={{ width: `${Math.max(3, Math.min(100, percent))}%` }} />
                </div>
              )}
              {issue?.id === v.id && <p role="alert" className="downloadIssue">{issue.text}</p>}
            </div>
            <div className="voiceActions">
              {v.installed ? (
                <>
                  <button type="button" className="osLink iconOnly" aria-label={`Hear ${v.name}`} title="Hear a sample"
                    disabled={disabled} onClick={() => void api.speakWith(sample(v), v.id).catch(() => {})}><Play /></button>
                  <button type="button" className="osLink iconOnly" aria-label={`Delete ${v.name}`} title="Delete this voice"
                    disabled={!!busy} onClick={() => void remove(v)}><Trash2 /></button>
                  <button type="button" role="radio" aria-checked={chosen === v.id} className={chosen === v.id ? "osAction" : "osLink"}
                    disabled={disabled} onClick={() => choose(v.id)}>
                    {chosen === v.id ? <><Check /> In use</> : "Use"}
                  </button>
                </>
              ) : (
                <button type="button" className="osLink" disabled={!!busy || disabled || !v.runtimeReady}
                  onClick={() => void download(v)}>
                  {busy === v.id ? `Downloading ${Math.round(percent)}%` : "Download"}
                </button>
              )}
            </div>
          </div>
        ))}
      </div>
      {runtimeMissing && <p className="cardHelp">The natural voice runner is missing from this install. Reinstall OpenSkydive to use these voices.</p>}
    </section>
  );
}
