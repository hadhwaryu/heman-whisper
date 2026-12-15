import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("the macOS bundle uses a separate WhisperPace identity", () => {
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  expect(config.productName).toBe("WhisperPace");
  expect(config.identifier).toBe("com.hadhwaryu.hemanwhisper");
});

test("local bundles have no upstream update channel", () => {
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  expect(config.bundle.createUpdaterArtifacts).toBe(false);
  expect(config.plugins?.updater).toBeUndefined();
  const footer = readFileSync("src/components/footer/Footer.tsx", "utf8");
  expect(footer).not.toContain("<UpdateChecker");
});

test("Accessibility recovery names the installed app in every locale", () => {
  for (const path of new Bun.Glob(
    "src/i18n/locales/*/translation.json",
  ).scanSync(".")) {
    const copy = readFileSync(path, "utf8");
    expect(copy.match(/"accessibilityRequired":\s*"([^"]*)"/)?.[1]).toContain(
      "WhisperPace",
    );
  }
});

test("both readers recognize existing portable installations", () => {
  for (const file of [
    "src-tauri/src/portable.rs",
    "src-tauri/nsis/installer.nsi",
  ]) {
    const source = readFileSync(file, "utf8");
    expect(source).toContain('"Heman Whisper Portable Mode"');
    expect(source).toContain('"WhisperPace Portable Mode"');
  }
});
