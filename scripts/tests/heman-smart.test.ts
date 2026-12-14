import { expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";

test("Smart requests cannot follow redirects or use a non-loopback transport", () => {
  const client = readFileSync("src-tauri/src/llm_client.rs", "utf8");
  expect(client.includes("Policy::none()")).toBe(true);
  expect(client.includes("Smart mode requires an HTTP loopback endpoint")).toBe(
    true,
  );
});

test("recording cleanup follows the shortcut and one-way upgrade", () => {
  const actions = readFileSync("src-tauri/src/actions.rs", "utf8");
  const coordinator = readFileSync(
    "src-tauri/src/transcription_coordinator.rs",
    "utf8",
  );
  const cleanup = readFileSync("src-tauri/src/cleanup_text.rs", "utf8");
  expect(actions).toContain(
    "transcription_coordinator::upgraded_to_smart(app)",
  );
  expect(cleanup).toContain('"transcribe" => Cleanup::Light');
  expect(cleanup).toContain('"transcribe" if upgraded => Cleanup::Smart');
  expect(cleanup).toContain('"transcribe_with_post_process" => Cleanup::Smart');
  for (const id of [
    "transcribe",
    "transcribe_with_post_process",
    "transcribe_raw",
  ]) {
    expect(actions).toContain(`"${id}".to_string()`);
    expect(coordinator).toContain(`"${id}"`);
  }
});

test("English shortcuts and overlay distinguish Light and Smart Cleanup", () => {
  const copy = JSON.parse(
    readFileSync("src/i18n/locales/en/workspace.json", "utf8"),
  );
  expect(copy.light).toBe("Light Cleanup");
  expect(copy.smart).toBe("Smart Cleanup");
  expect(copy.overlayLight).toBe("LIGHT");
  expect(copy.overlaySmart).toBe("SMART");
  expect(copy.cleaning).toBe("Cleaning up…");
  expect(copy.refining).toBe("Refining…");
});

test("every live fallback notice identifies Light Cleanup", () => {
  for (const locale of readdirSync("src/i18n/locales")) {
    const { errors } = JSON.parse(
      readFileSync(`src/i18n/locales/${locale}/translation.json`, "utf8"),
    );
    expect(errors.postProcessFailedTitle).toContain("Light");
    expect(errors.postProcessFailed).toContain("Smart");
    expect(errors.postProcessFailed).toContain("Light");
  }
});
