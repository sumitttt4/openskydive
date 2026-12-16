import { describe, expect, it } from "vitest";
import { keepRecent, parseWorkflows, withContext } from "./workflows";

describe("workspace", () => {
  it("accepts only bounded plain text and removes duplicates", () => {
    expect(parseWorkflows('[" A ", "A", "B"]')).toEqual(["A", "B"]);
    for (const value of [[{}], [""], Array(51).fill("A"), ["A".repeat(2001)], null]) {
      expect(() => parseWorkflows(JSON.stringify(value))).toThrow();
    }
  });
  it("omits context unless enabled", () => {
    expect(withContext("draft", "brief", false)).toBe("draft");
    expect(withContext("draft", "brief", true)).toContain("brief");
  });
  it("bounds snapshot count and size", () => {
    const list = Array.from({ length: 6 }, (_, n) => ({ id: String(n), jpeg: "a" }));
    expect(keepRecent(list, list[2]).map(i => i.id)).toEqual(["2", "0", "1", "3", "4"]);
    expect(keepRecent(list, { id: "big", jpeg: "x".repeat(1800000) })).toHaveLength(1);
  });
});


import { readWorkspace, workspaceKey } from "./workflows";
it("retains only bounded notes for saved workflows",()=>{
  localStorage.setItem(workspaceKey,JSON.stringify({saved:["draft"],notes:[["draft","a".repeat(550)],["unused","secret"],["draft","duplicate"]]}));
  expect(readWorkspace().notes).toEqual([["draft","a".repeat(500)]]);
  localStorage.removeItem(workspaceKey);
});
it("supports legacy workspaces without workflow notes",()=>{
  localStorage.setItem(workspaceKey,JSON.stringify({saved:["draft"],context:"short"}));
  expect(readWorkspace()).toMatchObject({saved:["draft"],notes:[],context:"short"});
  localStorage.removeItem(workspaceKey);
});

import templates from "./templates.json";
import {catalog, workflowPath} from "../../web/src/app/catalog";
it("maps each website link to the identical built-in Windows draft",()=>{
  const slugs=catalog.map(([,title])=>workflowPath(title).split("/")[1]);
  expect(new Set(slugs).size).toBe(catalog.length);
  expect(slugs.sort()).toEqual(Object.keys(templates).sort());
  for(const [,title,prompt] of catalog) {
    const slug=workflowPath(title).split("/")[1];
    expect(slug).toMatch(/^[a-z0-9-]+$/);
    expect(templates[slug as keyof typeof templates]).toEqual([title,prompt]);
  }
});
