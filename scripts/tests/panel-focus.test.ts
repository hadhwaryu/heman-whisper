import { expect, test } from "bun:test";

const source = await Bun.file(
  new URL("../../src-tauri/src/overlay.rs", import.meta.url),
).text();

test("the Mac panel keeps keyboard focus in the destination even when clicked", () => {
  const panel = source.slice(
    source.indexOf("match PanelBuilder"),
    source.indexOf("fn preview_allowed"),
  );
  expect(panel).toContain(".nonactivating_panel()");
  expect(panel).toContain(".focused(false)");
  expect(panel).toContain(".accept_first_mouse(true)");
  expect(source).toContain("can_become_key_window: false");
  expect(source).toContain("can_become_main_window: false");
  expect(panel).toContain(".no_activate(true)");
  const show = source.slice(
    source.indexOf("fn show_overlay_state_on_main"),
    source.indexOf("pub fn emit_recording_ready"),
  );
  expect(show).toContain("panel.order_front_regardless()");
  expect(show).not.toContain("make_key");
});

test("a stale dismissal cannot hide a new recording", () => {
  const hide = source.slice(
    source.indexOf("pub fn hide_recording_overlay"),
    source.indexOf("// Cached"),
  );
  expect(hide).toMatch(
    /hide-overlay[\s\S]*!= scheduled_at[\s\S]*return;[\s\S]*window_clone\.hide/,
  );
});

test("Live sends the final recognition through the selected cleanup before insertion", async () => {
  const actions = await Bun.file(
    new URL("../../src-tauri/src/actions.rs", import.meta.url),
  ).text();
  const stop = actions.slice(
    actions.indexOf("let preview_session = recording_session()"),
    actions.indexOf("field.paste(final_text"),
  );
  expect(stop).toMatch(
    /complete_unless_cancelled\(\s*process_live_output\(\s*&settings,\s*&transcription,\s*mode,/,
  );
  expect(stop).toContain("let final_text = processed.final_text;");
  expect(stop).toContain("verified_recording_target(target)");
});
