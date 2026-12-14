import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("dictation keeps history off until a retention policy is selected", () => {
  const settings = readFileSync("src-tauri/src/settings.rs", "utf8");
  expect(settings).toContain(
    "fn default_history_limit() -> usize {\n    0\n}",
  );
});

test("live output cannot run the upstream executable hook or global paste on macOS", () => {
  const actions = readFileSync("src-tauri/src/actions.rs", "utf8");
  expect(actions).not.toContain("crate::transcription_hook::apply");
  expect(actions).toContain('Mutex<Option<FocusedField>>');
  expect(actions).toContain(".insert(&final_text)");
});
