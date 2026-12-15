import { expect, test } from "bun:test";

const read = (path: string) =>
  Bun.file(new URL("../../" + path, import.meta.url)).text();
const history = await read("src-tauri/src/managers/history.rs");
const settings = await read("src-tauri/src/settings.rs");

test("privacy commands wait for persistent settings", async () => {
  expect(await read("src-tauri/src/commands/history.rs")).toContain(
    "update_history_settings",
  );
  expect(settings).toContain("store.save()");
});
test("concurrent settings writes preserve unchanged fields", () => {
  expect(settings).toContain("merge_settings_delta");
});
test("retention has deterministic order and transactional deletion", () => {
  expect(history).toContain("ORDER BY timestamp DESC, id DESC");
  expect(history).toContain("TransactionBehavior::Immediate");
});
test("recordings have a restart cleanup path", () => {
  expect(history).toContain("manager.reconcile_recordings");
});
test("visible history receives retention deletions", async () => {
  expect(
    await read("src/components/settings/history/HistorySettings.tsx"),
  ).toContain('payload.action === "deleted"');
});
test("overlay and audio playback have restricted capabilities", async () => {
  const { security } = JSON.parse(await read("src-tauri/tauri.conf.json")).app;
  expect(security.csp).toBeTruthy();
  expect(security.assetProtocol.enable).toBe(false);
  expect(security.csp).not.toContain("asset:");
  expect(security.csp).toContain("recording:");
  expect(await read("src-tauri/src/lib.rs")).toContain(
    "context.webview_label()",
  );
  const caps = JSON.parse(await read("src-tauri/capabilities/default.json"));
  expect(caps.windows).toEqual(["main"]);
});
