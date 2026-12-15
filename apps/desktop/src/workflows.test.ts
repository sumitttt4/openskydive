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
