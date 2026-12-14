import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("Smart requests cannot follow redirects or use a non-loopback transport", () => {
  const client = readFileSync("src-tauri/src/llm_client.rs", "utf8");
  expect(client.includes("Policy::none()")).toBe(true);
  expect(client.includes("Smart mode requires an HTTP loopback endpoint")).toBe(
    true,
  );
});

test("normal dictation honors Smart and the coordinator handles a separate Light override", () => {
  const actions = readFileSync("src-tauri/src/actions.rs", "utf8");
  const coordinator = readFileSync(
    "src-tauri/src/transcription_coordinator.rs",
    "utf8",
  );
  expect(
    actions.includes('"transcribe" => settings.post_process_enabled'),
  ).toBe(true);
  expect(actions.includes('"transcribe_raw".to_string()')).toBe(true);
  expect(coordinator.includes('"transcribe_raw"')).toBe(true);
});

test("English shortcuts name Light and Smart and distinguish the primary binding", () => {
  const translation = JSON.parse(
    readFileSync("src/i18n/locales/en/translation.json", "utf8"),
  );

  expect(translation.settings.general.shortcut.bindings.transcribe.name).toBe(
    "Primary Dictation Shortcut",
  );
  const workspace = JSON.parse(
    readFileSync("src/i18n/locales/en/workspace.json", "utf8"),
  );
  expect(workspace.lightShortcut).toBe("Light Dictation Shortcut");
  expect(workspace.smartShortcut).toBe("Smart Dictation Shortcut");
  expect(
    translation.settings.general.shortcut.bindings.transcribe_raw.name,
  ).toBe(workspace.lightShortcut);
  expect(translation.overlay.processing).toBe("AI cleanup...");
});
