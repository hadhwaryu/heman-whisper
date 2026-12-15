import { expect, test } from "bun:test";
import { checkIdentity } from "../mac-update";

const signed =
  "Identifier=com.hadhwaryu.hemanwhisper\nTeamIdentifier=ABC123\nAuthority=Developer ID Application: Example (ABC123)";
test("ad-hoc builds cannot replace a working installation", () => {
  expect(() =>
    checkIdentity(
      "Identifier=com.hadhwaryu.hemanwhisper\nSignature=adhoc\nTeamIdentifier=not set",
    ),
  ).toThrow("Developer ID");
});
test("accept signed Whisper builds only", () => {
  expect(checkIdentity(signed)).toBe("ABC123");
  expect(() => checkIdentity(signed.replace("hemanwhisper", "other"))).toThrow(
    "bundle",
  );
  expect(() =>
    checkIdentity(
      signed.replace("Developer ID Application", "Apple Development"),
    ),
  ).toThrow("Developer ID");
});

import { readFileSync } from "node:fs";
test("packaged debug launches cannot export bindings relative to the app", () => {
  const lib = readFileSync("src-tauri/src/lib.rs", "utf8");
  expect(lib.includes('"../src/bindings.ts"')).toBe(false);
});
test("permission preflight precedes recording and target capture precedes overlay", () => {
  const actions = readFileSync("src-tauri/src/actions.rs", "utf8").split(
    "impl ShortcutAction for TranscribeAction",
  )[1];
  expect(actions.indexOf("NoticeCode::AccessibilityRequired")).toBeGreaterThan(
    0,
  );
  expect(actions.indexOf("NoticeCode::AccessibilityRequired")).toBeLessThan(
    actions.indexOf("initiate_model_load"),
  );
  expect(actions.indexOf("FocusedField::capture()")).toBeLessThan(
    actions.indexOf("show_recording_overlay("),
  );
});
test("macOS overlay orders the panel without asking for key focus", () => {
  const overlay = readFileSync("src-tauri/src/overlay.rs", "utf8");
  const show = overlay
    .split("let show_started =")[1]
    .split("let show_elapsed")[0];
  expect(show).toContain("panel.order_front_regardless()");
  expect(show).toMatch(
    /#\[cfg\(not\(target_os = "macos"\)\)\]\s*if overlay_window\.show\(\)\.is_err\(\)\s*\{\s*return;/,
  );
});

test("codesign receives the earlier designated requirement as a literal", async () => {
  const { requirementArgs } = await import("../mac-update");
  expect(requirementArgs("identifier app", "/tmp/Test.app")).toEqual([
    "--verify",
    "-R=identifier app",
    "/tmp/Test.app",
  ]);
});

test("update checks include the previous app name during a rename", async () => {
  const { installedApps } = await import("../installed-apps");
  const legacy = "/Applications/Heman Whisper.app";
  const current = "/Applications/WhisperPace.app";
  expect(installedApps("/Applications", (path) => path === legacy)).toEqual([
    legacy,
  ]);
  expect(installedApps("/Applications", () => true)).toEqual([current, legacy]);
  expect(installedApps("/Applications", () => false)).toEqual([]);
});
