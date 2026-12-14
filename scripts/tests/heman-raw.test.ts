import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("missing legacy history limits still default to zero", () => {
  const settings = readFileSync("src-tauri/src/settings.rs", "utf8");
  expect(settings).toContain("fn default_history_limit() -> usize {\n    0\n}");
});

test("macOS dictation sends process-directed paste through the recorded target", () => {
  const actions = readFileSync("src-tauri/src/actions.rs", "utf8");
  const field = readFileSync("src-tauri/src/paste_tx/focused_field.rs", "utf8");
  const paste = readFileSync("src-tauri/src/paste_tx/macos.rs", "utf8");
  expect(actions).not.toContain("crate::transcription_hook::apply");
  expect(actions).toContain("Mutex<Option<FocusedField>>");
  expect(actions).toContain(
    ".and_then(|field| field.paste(final_text, &ah_clone))",
  );
  expect(field).toContain("CGEventPostToPid");
  expect(field).toContain("self.check_same_focus()?");
  expect(paste).toContain("ClipboardHandling::DontModify");
});

test("paste does not depend on Accessibility's direct text setters", () => {
  const field = readFileSync("src-tauri/src/paste_tx/focused_field.rs", "utf8");
  expect(field).not.toContain("AXUIElementIsAttributeSettable");
  expect(field).not.toContain("AXSelectedTextRange");
  const selection = readFileSync("src-tauri/src/paste_tx/selection.rs", "utf8");
  expect(selection).toContain('attribute(element, "AXSelectedTextRange")');
  expect(selection).not.toContain("AXUIElementSetAttributeValue");
  expect(selection).not.toContain("AXUIElementIsAttributeSettable");
  expect(field).toContain("!can_insert(selection_range(&self.element))");
  expect(field).toContain("AXSecureTextField");
});
