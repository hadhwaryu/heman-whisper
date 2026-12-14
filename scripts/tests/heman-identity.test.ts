import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("the macOS bundle uses a separate Heman Whisper identity", () => {
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  expect(config.productName).toBe("Heman Whisper");
  expect(config.identifier).toBe("com.hadhwaryu.hemanwhisper");
});

test("local bundles have no upstream update channel", () => {
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  expect(config.bundle.createUpdaterArtifacts).toBe(false);
  expect(config.plugins?.updater).toBeUndefined();
  const footer = readFileSync("src/components/footer/Footer.tsx", "utf8");
  expect(footer).not.toContain("<UpdateChecker");
});
