"use client";

import { useState } from "react";

export const catalog = [
  ["Notes", "Launch checklist", "In a blank Notepad document, draft three checks for testing a Windows installer. Leave the file unsaved."],
  ["Browser", "Find documentation", "In a new browser tab, search for Microsoft Windows keyboard shortcuts. Stop at the search results."],
  ["Review", "Explain an error", "Read the visible error. Explain what it means and suggest one next step. Do not click or type."],
  ["Notes", "Meeting outline", "In an empty Notepad window, write a meeting outline with sections for decisions, open questions and next steps. Leave it unsaved."],
  ["Review", "Read a chart", "Summarize the visible chart in two sentences. Mention any axis labels you cannot read. Do not interact with the app."],
  ["Browser", "Find a section", "Use Find on the current page to locate the word installation. Stop after highlighting the first match."],
  ["Review", "Compare options", "Read the visible comparison table. List the differences between the first two options without clicking or purchasing anything."],
  ["Notes", "Draft a bug report", "In a blank Notepad document, write a bug report template with headings for environment, steps, expected result and actual result. Leave it unsaved."],
] as const;

export function WorkflowLibrary() {
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("All");
  const [edits, setEdits] = useState<Record<string, string>>({});
  const results = catalog.filter(([group, title, task]) =>
    (category === "All" || group === category) &&
    [title, task, group].join(" ").toLowerCase().includes(search.trim().toLowerCase())
  );
  return (
    <section className="library" id="workflows" aria-labelledby="workflow-title">
      <small>Community library</small>
      <h2 id="workflow-title">Start with a task.</h2>
      <p>Choose a prompt, edit it here, then import the JSON in Mission Control under Workflows.
        Review the text and try Dry-Run first. Edits stay in this tab until you reload.</p>
      <div className="filters">
        <input aria-label="Search workflows" type="search" placeholder="Search tasks…" value={search} onChange={e => setSearch(e.target.value)} />
        <select aria-label="Filter by category" value={category} onChange={e => setCategory(e.target.value)}>
          {["All", ...new Set(catalog.map(([group]) => group))].map(group => <option key={group}>{group}</option>)}
        </select>
        <span role="status">{results.length} {results.length === 1 ? "task" : "tasks"}</span>
      </div>
      {results.map(([group, title, task]) => {
        const value = edits[title] ?? task;
        return (
          <details key={title}>
            <summary>{title}<span>{group}</span></summary>
            <textarea aria-label={title} rows={3} maxLength={2000} value={value}
              onChange={e => setEdits({ ...edits, [title]: e.target.value })} />
            <div className="links">
              {value.trim() && <a className="primary" download={title.toLowerCase().replaceAll(" ", "-") + ".json"}
                href={"data:application/json;charset=utf-8," + encodeURIComponent(JSON.stringify([value.trim()]))}>Download JSON ↓</a>}
              <button type="button" onClick={() => setEdits({ ...edits, [title]: task })}>Reset prompt</button>
            </div>
          </details>
        );
      })}
      {!results.length && <button onClick={() => { setSearch(""); setCategory("All"); }}>Clear filters</button>}
      <p>Have a useful task? <a href="https://github.com/sumitttt4/openskydive/issues/new?title=Workflow%20suggestion&body=Task%20title%3A%0A%0APlain-text%20prompt%20without%20private%20data%3A%0A%0AExpected%20result%3A">Suggest a workflow on GitHub ↗</a></p>
    </section>
  );
}
