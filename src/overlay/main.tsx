import React from "react";
import ReactDOM from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import RecordingOverlay from "./RecordingOverlay";
import { applyTheme, getStoredTheme } from "@/lib/utils/theme";
import type { Theme } from "@/bindings";
import i18n, { getSupportedLanguage } from "@/i18n";
import { invoke } from "@tauri-apps/api/core";

// A separate webview from the settings window, so the overlay has to set
// `data-theme` on its own document: last-known theme before render (shared
// localStorage) to avoid a flash, reconcile with the persisted setting in case
// the overlay booted first, then follow live changes.
applyTheme(getStoredTheme());
void invoke<[string, Theme]>("overlay_preferences")
  .then(([language, theme]) => {
    applyTheme(theme);
    const supported = getSupportedLanguage(language);
    if (supported) void i18n.changeLanguage(supported);
  })
  .catch(() => {});
listen<Theme>("theme-changed", (event) => applyTheme(event.payload));

// The overlay floats over other apps, so a stray right-click must not open the
// webview's default menu (Reload, Save as, Print, ...). Kept in dev for Inspect.
if (import.meta.env.PROD) {
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RecordingOverlay />
  </React.StrictMode>,
);
