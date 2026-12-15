import type { AppTheme } from "./types";

const KEY = "bw-app-theme";

function resolve(theme: AppTheme): "light" | "dark" {
  if (theme === "system") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return theme;
}

/** Applies the theme to <html> and keeps following the OS while set to "system". Returns a cleanup fn. */
export function applyAppTheme(theme: AppTheme): () => void {
  const set = () => document.documentElement.classList.toggle("dark", resolve(theme) === "dark");
  set();
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    /* storage unavailable */
  }
  if (theme !== "system") return () => {};
  const mq = window.matchMedia("(prefers-color-scheme: dark)");
  mq.addEventListener("change", set);
  return () => mq.removeEventListener("change", set);
}

/** Called before React renders so the window never flashes the wrong theme. */
export function applyCachedTheme() {
  let cached: AppTheme = "light";
  try {
    cached = (localStorage.getItem(KEY) as AppTheme) || "light";
  } catch {
    /* storage unavailable */
  }
  document.documentElement.classList.toggle("dark", resolve(cached) === "dark");
}
