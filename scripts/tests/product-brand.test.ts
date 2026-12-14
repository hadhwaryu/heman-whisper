import { readFileSync } from "node:fs";
import { expect, test } from "bun:test";

test("both menu titles identify the installed product", async () => {
  const tray = await Bun.file("src-tauri/src/tray.rs").text();
  expect(tray.match(/"Heman Whisper v\{\}(?: \(Dev\))?"/g)?.sort()).toEqual(
    ['"Heman Whisper v{}"', '"Heman Whisper v{} (Dev)"'].sort(),
  );
});

test("public pages, settings and translations have no former branding", async () => {
  const files = [
    "README.md",
    "BUILD.md",
    "site/index.html",
    "src/components/settings/about/AboutSettings.tsx",
    "src-tauri/src/llm_client.rs",
    ...new Bun.Glob("src/content/release-notes/*.md").scanSync(),
    ...new Bun.Glob("src/i18n/locales/*/translation.json").scanSync(),
  ];
  expect(
    files.filter((path) => /handy/i.test(readFileSync(path, "utf8"))),
  ).toEqual([]);
});

test("new recordings, logs, help and file drop use the current identity", () => {
  for (const path of [
    "src-tauri/src/actions.rs",
    "src-tauri/src/managers/transcription_jobs.rs",
    "src-tauri/src/lib.rs",
    "src-tauri/src/cli.rs",
    "src/components/FileDropOverlay.tsx",
  ]) {
    expect(
      readFileSync(path, "utf8").match(
        /"handy-(file-)?\{|file_name: Some\("handy"|HandyHand|\/\/\/.*Handy/g,
      ),
    ).toBeNull();
  }
});

test("the app bundle excludes retired hand icons", () => {
  expect([
    ...new Bun.Glob("src-tauri/resources/handy*.png").scanSync(),
  ]).toEqual([]);
});

test("packaging and onboarding direct users to this project", () => {
  for (const path of [
    "flake.nix",
    "nix/module.nix",
    "nix/hm-module.nix",
    "src/components/onboarding/LinuxGuide.tsx",
  ]) {
    const source = readFileSync(path, "utf8");
    expect(source).not.toMatch(/Handy|handy\.computer/);
    expect(source).toMatch(/Heman Whisper|hadhwaryu\/heman-whisper/);
  }
});
