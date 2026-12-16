import { useEffect, useState } from "react";
import { api, listenEvent } from "./tauriApi";
import { applyAppTheme } from "./theme";
import type { AppSettings, ModelDescriptor } from "./types";
import { Capsule } from "./components/Capsule";
import { SkydiveDashboard } from "./components/SkydiveDashboard";
import { StageOverlay } from "./components/StageOverlay";

export function App() {
  const params = new URLSearchParams(window.location.search);
  const view = params.get("view");
  const isCapsule = view === "capsule";
  const isStage = view === "stage";

  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [models, setModels] = useState<ModelDescriptor[]>([]);

  const [attempt,retry]=useState(0);
  const timeoutMessage = "Startup timed out. Check the desktop connection.";
  const [failure,fail]=useState("");
  useEffect(() => {
    if (isCapsule || isStage) return;
    let active=true;
    fail("");
    const timer=setTimeout(()=>{
      if(active) fail(current => current || timeoutMessage);
    },15000);
    Promise.allSettled([
      api.getSettings().then(s=>{if(active)setSettings(s)}).catch(e=>{if(active)fail("Could not load settings. "+String(e))}),
      api.listModels().then(m=>{if(active)setModels(m)}).catch(e=>{if(active)fail("Could not list local models. "+String(e))})
    ]).then(() => {
      clearTimeout(timer);
      if (active) fail(current => current === timeoutMessage ? "" : current);
    });
    return ()=>{active=false;clearTimeout(timer)};
  }, [isCapsule, isStage, attempt]);

  useEffect(() => {
    if (isCapsule || isStage || !settings) return;
    return applyAppTheme(settings.appTheme ?? "dark");
  }, [isCapsule, isStage, settings?.appTheme]);

  useEffect(() => {
    if (isCapsule || isStage) return;
    let disposed=false;
    let unlisten: (() => void) | undefined;
    listenEvent<AppSettings>("settings://updated", (s) => setSettings(s)).then(
      (fn) => { if(disposed) fn(); else unlisten=fn; },
    ).catch(()=>{if(!disposed)fail("Settings updates disconnected.")});
    return () => {disposed=true;unlisten?.()};
  }, [isCapsule, isStage, attempt]);

  useEffect(()=>{
    if(settings && !failure && models.some(m=>m.runtimeReady) && !isCapsule && !isStage)
      void api.dashboardReady().catch(()=>{});
  },[settings,models,failure,isCapsule,isStage]);

  if (isStage) {
    return <StageOverlay />;
  }

  if (isCapsule) {
    return <Capsule />;
  }

  const warning=failure && <div role="alert" className="fixed top-3 left-3 right-3 z-50 bg-surface text-ink p-3">
    {failure} <button className="underline" onClick={()=>retry(n=>n+1)}>Retry</button>
  </div>;
  if (!settings) {
    return (
      <div className="h-screen w-screen flex items-center justify-center bg-canvas text-muted text-[13px]">
        {warning || "Loading OpenSkydive..."}
      </div>
    );
  }

  return (
    <>{warning}<SkydiveDashboard
      settings={settings}
      models={models}
      onSettingsChanged={(updated) => setSettings(updated)}
      onModelsChanged={(updated) => setModels(updated)}
    /></>
  );
}

export default App;
