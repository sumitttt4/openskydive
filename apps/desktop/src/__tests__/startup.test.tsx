import { afterEach, expect, it, vi } from "vitest";
import { act, cleanup, render, screen } from "@testing-library/react";
import { App } from "../App";
import { api } from "../tauriApi";

vi.mock("../components/SkydiveDashboard", () => ({ SkydiveDashboard: () => null }));

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it("signals readiness after slow startup finishes without a manual retry", async () => {
  const settings = await api.getSettings();
  const models = await api.listModels();
  vi.useFakeTimers();
  vi.spyOn(api, "getSettings").mockImplementation(() =>
    new Promise(resolve => setTimeout(() => resolve(settings), 16000)));
  vi.spyOn(api, "listModels").mockResolvedValue([{ ...models[0], runtimeReady: true }]);
  const ready = vi.spyOn(api, "dashboardReady");
  render(<App />);
  await act(async () => { await vi.advanceTimersByTimeAsync(15000); });
  expect(screen.getByRole("alert").textContent).toContain("Startup timed out");
  expect(ready).not.toHaveBeenCalled();
  await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
  expect(screen.queryByRole("alert")).toBeNull();
  expect(ready).toHaveBeenCalledOnce();
});
