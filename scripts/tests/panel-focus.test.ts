import { expect, test } from "bun:test";

const source = await Bun.file(
  new URL("../../src-tauri/src/overlay.rs", import.meta.url),
).text();

test("the Mac panel waits for a click and accepts keys only during Live", () => {
  const panel = source.slice(
    source.indexOf("match PanelBuilder"),
    source.indexOf("fn preview_allowed"),
  );
  expect(panel).toContain(".nonactivating_panel()");
  expect(panel).toContain(".focused(false)");
  expect(panel).toContain(".accept_first_mouse(true)");
  expect(source.includes("can_become_key_window: editor_available()")).toBe(
    true,
  );
  const show = source.slice(
    source.indexOf("fn show_overlay_state_on_main"),
    source.indexOf("pub fn emit_recording_ready"),
  );
  expect(show).toContain("panel.order_front_regardless()");
  expect(show).not.toContain("make_key");
});

test("hiding releases the editor before fading unless another take owns it", () => {
  const hide = source.slice(
    source.indexOf("pub fn hide_recording_overlay"),
    source.indexOf("// Cached"),
  );
  expect(hide).toMatch(
    /run_on_main_thread[\s\S]*== scheduled_at[\s\S]*release_editor\(&handle\)[\s\S]*hide-overlay/,
  );
  expect(source.includes("panel.resign_key_window()")).toBe(true);
});
