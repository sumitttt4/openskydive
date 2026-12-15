export const starters = [
  "In the open document, find the heading called Release notes and highlight it.",
  "In Notepad, draft a three-item checklist for testing a Windows installer.",
  "In Edge, open a new tab and search for Windows keyboard shortcuts.",
  "Read the visible error message and explain the next step without clicking anything.",
];

export type Workspace = { saved: string[]; context: string; notes: [string,string][]; onboarded: boolean };
export const workspaceKey = "openskydive.workspace.v1";
export const historyKey = "openskydive.snapshots.v1";

export function parseWorkflows(input: string): string[] {
  const data: unknown = JSON.parse(input);
  if (!Array.isArray(data) || data.length > 50 ||
      !data.every(item => typeof item === "string" && item.trim() && item.length <= 2000)) {
    throw new Error("Use a JSON array of up to 50 plain-text tasks, each up to 2,000 characters.");
  }
  return [...new Set(data.map(item => item.trim()))];
}

export function readWorkspace(): Workspace {
  try {
    const raw = JSON.parse(localStorage.getItem(workspaceKey) || "{}");
    const saved = parseWorkflows(JSON.stringify(raw.saved ?? []));
    const notes: [string,string][] = [];
    for(const pair of Array.isArray(raw.notes) ? raw.notes : []) {
      if(Array.isArray(pair) && saved.includes(pair[0]) && typeof pair[1]==="string" &&
         !notes.some(([task])=>task===pair[0])) notes.push([pair[0],pair[1].slice(0,500)]);
    }
    return {
      saved, notes,
      context: typeof raw.context === "string" ? raw.context.slice(0, 800) : "",
      onboarded: raw.onboarded === true,
    };
  } catch {
    return { saved: [], notes: [], context: "", onboarded: false };
  }
}

export function withContext(task: string, context: string, enabled: boolean) {
  return enabled && context.trim() ? task + "\n\nUser preferences:\n" + context.trim() : task;
}

export type Snapshot = { id: string; jpeg: string };
export function readSnapshots(): Snapshot[] {
  try {
    const value = JSON.parse(localStorage.getItem(historyKey) || "[]");
    if (!Array.isArray(value)) return [];
    return value.filter(s => typeof s?.id === "string" && typeof s.jpeg === "string").slice(0, 5);
  } catch { return []; }
}

export function keepRecent(items: Snapshot[], next: Snapshot): Snapshot[] {
  if (next.jpeg.length > 1800000) throw new Error("Preview too large to save.");
  const result = [next];
  let size = next.jpeg.length;
  for (const item of items) {
    if (item.id === next.id) continue;
    size += item.jpeg.length;
    if (size > 1800000 || result.length === 5) break;
    result.push(item);
  }
  return result;
}

