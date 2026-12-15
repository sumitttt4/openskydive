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

  useEffect(() => {
    if (isCapsule || isStage) return;
    Promise.all([api.getSettings(), api.listModels()]).then(([s, m]) => {
      setSettings(s);
      setModels(m);
    });
  }, [isCapsule, isStage]);

  useEffect(() => {
    if (isCapsule || isStage || !settings) return;
    return applyAppTheme(settings.appTheme ?? "dark");
  }, [isCapsule, isStage, settings?.appTheme]);

  useEffect(() => {
    if (isCapsule || isStage) return;
    let unlisten: (() => void) | undefined;
    listenEvent<AppSettings>("settings://updated", (s) => setSettings(s)).then(
      (fn) => (unlisten = fn),
    );
    return () => unlisten?.();
  }, [isCapsule, isStage]);

  if (isStage) {
    return <StageOverlay />;
  }

  if (isCapsule) {
    return <Capsule />;
  }

  if (!settings) {
    return (
      <div className="h-screen w-screen flex items-center justify-center bg-canvas text-muted text-[13px]">
        Loading OpenSkydive...
      </div>
    );
  }

  return (
    <SkydiveDashboard
      settings={settings}
      models={models}
      onSettingsChanged={(updated) => setSettings(updated)}
      onModelsChanged={(updated) => setModels(updated)}
    />
  );
}

export default App;
