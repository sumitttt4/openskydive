import { describe, expect, it } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { App } from "../App";

describe("OpenSkydive Windows Desktop UI", () => {
  it("renders Mission Control in Dry-Run mode by default and switches tabs", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Windows Voice & Screen Agent")).toBeTruthy();
    });

    expect(screen.getByText("OpenSkydive")).toBeTruthy();
    expect(screen.getAllByText("Dry-Run").length).toBeGreaterThan(0);

    // Switch to Models & Keys tab
    fireEvent.click(screen.getByText("Models & Keys"));
    expect(screen.getByText("Models & Providers")).toBeTruthy();
    expect(screen.getByText("OpenRouter")).toBeTruthy();
    expect(screen.getByText("Ollama / LM Studio (Local)")).toBeTruthy();

    // Switch to Safety & Hooks tab
    fireEvent.click(screen.getByText("Safety & Hooks"));
    expect(screen.getByText("Windows Safety Gate & Killswitch")).toBeTruthy();
    expect(screen.getByText("Double-Esc Killswitch")).toBeTruthy();
  });

  it("can capture a Windows Screen + UIA snapshot in preview mode", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Snapshot")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Snapshot"));

    await waitFor(() => {
      expect(screen.getByText("Address and search bar")).toBeTruthy();
    });
  });
});
