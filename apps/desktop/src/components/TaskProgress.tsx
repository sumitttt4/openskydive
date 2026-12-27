import { useEffect, useState } from "react";
import { listenEvent } from "../tauriApi";
import type { AgentStatusEvent } from "../types";

/** Parts of the task that are finished, as counted by the AI. Null while there is only one. */
export interface TaskProgress {
  runId: string;
  done: number;
  total: number;
  part: string;
}

/** Progress of the run in `status`. A finished task has all its parts done. */
export function useTaskProgress(status: Pick<AgentStatusEvent, "runId" | "phase"> | null): TaskProgress | null {
  const [progress, setProgress] = useState<TaskProgress | null>(null);
  useEffect(() => {
    let closed = false;
    let off: (() => void) | undefined;
    listenEvent<TaskProgress>("agent://progress", setProgress)
      .then(fn => { if (closed) fn(); else off = fn; })
      .catch(() => {});
    return () => { closed = true; off?.(); };
  }, []);
  if (!progress || !status || progress.runId !== status.runId) return null;
  return status.phase === "completed" ? { ...progress, done: progress.total } : progress;
}

/** One segment per part, or one bar when there are too many to tell apart. */
export function ProgressBar({ done, total, part }: Omit<TaskProgress, "runId">) {
  return (
    <span className="taskProgress" role="progressbar" aria-valuemin={0} aria-valuemax={total} aria-valuenow={done}
      aria-label="Parts done" aria-valuetext={`${done} of ${total} done${part && done < total ? `. Now: ${part}` : ""}`}>
      {total <= 12
        ? Array.from({ length: total }, (_, i) => <i key={i} data-state={i < done ? "done" : i === done ? "now" : undefined} />)
        : <i data-state="done" style={{ flex: "none", width: `${(done / total) * 100}%` }} />}
    </span>
  );
}
