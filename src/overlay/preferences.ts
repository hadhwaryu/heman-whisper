import { invoke } from "@tauri-apps/api/core";
import type { Theme } from "@/bindings";
import i18n, { getSupportedLanguage } from "@/i18n";
import { applyTheme } from "@/lib/utils/theme";

let latest = 0;

export async function refreshOverlayPreferences() {
  const request = ++latest;
  try {
    const [language, theme] = await invoke<[string, Theme]>(
      "overlay_preferences",
    );
    if (request !== latest) return;
    applyTheme(theme);
    const supported = getSupportedLanguage(language);
    if (supported && supported !== i18n.language)
      await i18n.changeLanguage(supported);
  } catch {
    // Keep the current presentation when preferences are unavailable.
  }
}
