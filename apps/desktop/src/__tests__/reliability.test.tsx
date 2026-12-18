import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { providerProblem, redactTechnicalError } from "../components/providerFeedback";
import { classify } from "../live";
import { App } from "../App";

afterEach(() => {
  cleanup();
  localStorage.clear();
});

describe("Provider error sanitization & mapping", () => {
  it("redacts API keys and bearer tokens from technical error text", () => {
    const raw =
      "HTTP 401 key=AIzaSyAbCdEfGhIjKlMnOpQrStUvWxYz123456 Bearer eyJhbGciOiJIUzI1NiJ9.secret sk-proj-9876543210abcdef";
    const clean = redactTechnicalError(raw);
    expect(clean).not.toContain("AIzaSy");
    expect(clean).not.toContain("eyJhbGci");
    expect(clean).not.toContain("sk-proj-");
    expect(clean).toContain("[redacted]");
  });

  it("maps Gemini and provider failures to actionable non-technical guidance", () => {
    expect(providerProblem("HTTP 429 RESOURCE_EXHAUSTED")).toContain("Usage limit");
    expect(providerProblem("HTTP 401 API key not valid")).toContain("API key");
    expect(providerProblem("MAX_TOKENS reached before output")).toContain("Flash");
    expect(providerProblem("SAFETY blocked response")).toContain("declined");
    expect(providerProblem("vision not supported")).toContain("screenshots");
    expect(providerProblem("country not supported in region")).toContain("region");
  });
});

describe("Voice interruption classification", () => {
  it("classifies cancel that and stop task as interrupts distinct from ending Live", () => {
    expect(classify("cancel that")).toBe("interrupt");
    expect(classify("Stop task.")).toBe("interrupt");
    expect(classify("Stop listening")).toBe("stop");
    expect(classify("Instead, open Notepad")).toBe("correction");
  });
});

describe("Voice model self-test and Home starters", () => {
  it("offers quick starter commands on Mission Control and model self-test on Voice tab", async () => {
    render(<App />);
    fireEvent.click(await screen.findByText("Skip to Mission Control"));
    expect(await screen.findByText("Open Chrome")).toBeTruthy();
    expect(screen.getByText("Open GitHub")).toBeTruthy();

    fireEvent.click(screen.getByText("Open Chrome"));
    expect((screen.getByLabelText("Task") as HTMLInputElement).value).toBe("Open Chrome");

    // Switch to Voice & Hotkey tab and verify installed local model exposes Test, Repair, and Speech language selector
    fireEvent.click(screen.getByText("Voice & Hotkey"));
    expect((screen.getByLabelText("Speech language") as HTMLSelectElement).value).toBe("en");
    const testBtn = await screen.findByRole("button", { name: "Test" });
    fireEvent.click(testBtn);
    expect(await screen.findByText(/Speech model self-test passed/)).toBeTruthy();

    const repairBtn = screen.getByRole("button", { name: "Repair" });
    fireEvent.click(repairBtn);
    expect(await screen.findByText(/Speech model files repaired and verified/)).toBeTruthy();
  });
});

it("offers speech first and keeps the mode picker collapsed until requested", async () => {
  render(<App/>);
  fireEvent.click(await screen.findByText("Skip to Mission Control"));
  const task = await screen.findByLabelText("Task");
  expect(screen.getByRole("button",{name:"Speak"})).toBeTruthy();
  expect(screen.queryByRole("button",{name:"Preview"})).toBeNull();
  const picker = screen.getByLabelText("Control mode").closest("details");
  expect(picker?.open).toBe(false);
  fireEvent.click(picker!.querySelector("summary")!);
  expect(picker?.open).toBe(true);
  fireEvent.change(task,{target:{value:"Open Chrome"}});
  expect(screen.getByRole("button",{name:"Preview"})).toBeTruthy();
});
