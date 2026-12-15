import { readFileSync } from "node:fs";
import { expect, test } from "bun:test";

test("both menu titles identify the installed product", async () => {
  const tray = await Bun.file("src-tauri/src/tray.rs").text();
  expect(tray.match(/"WhisperPace v\{\}(?: \(Dev\))?"/g)?.sort()).toEqual(
    ['"WhisperPace v{}"', '"WhisperPace v{} (Dev)"'].sort(),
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
    expect(source).toMatch(/WhisperPace|hadhwaryu\/whisperpace/);
  }
});

test("project-owned paths and code use current names", () => {
  const tracked = Bun.spawnSync(["git", "ls-files", "-z"]);
  expect(tracked.exitCode).toBe(0);
  const paths = tracked.stdout.toString().split("\0").filter(Boolean);
  expect(paths.length).toBeGreaterThan(0);
  const violations = [];
  for (const path of paths) {
    if (/handy/i.test(path)) violations.push(path);
    if (
      path === "scripts/tests/product-brand.test.ts" ||
      !/\.(rs|tsx?|nix|md|json|toml|nsi|css|sh|py|html)$/.test(path)
    )
      continue;
    const lines = readFileSync(path, "utf8").split("\n");
    lines.forEach((line, index) => {
      // Keep existing external controls and serialized values readable.
      const compatible = line
        .replace(
          /\bHANDY_(?:DEBUG_MIC_READY_DELAY_MS|DISABLE_UPDATER|FORCE_AI_STUB|FORCE_TRANSCRIPTION_FAILURE|GDK_BACKEND|KEEP_VULKAN_IMPLICIT_LAYERS|METAL_RESIDENCY|NO_GTK_LAYER_SHELL|TEST_MODEL|TEST_WAV|TRANSCRIBE_WORKER_EXE|VC_REDIST_DIRS|WORKER_FAULT(?:_GPU_ONLY|_ONCE)?)\b/g,
          "",
        )
        .replace(
          /\bhandy\.(?:onboarding|theme)\b|Handy Portable Mode|\bhandy_keys\b/g,
          "",
        )
        .replace(
          /handy-computer|blob\.handy\.computer|handy-(keys|recorder)|handy_recorder|to_handy_string/g,
          "",
        );
      const rest = path.endsWith(".nix")
        ? compatible.replace(
            /(?:services|programs)\.handy\b|handy = self\.packages/g,
            "",
          )
        : compatible;
      if (/handy|hadhwaryu(?:\.github\.io)?\/h[eu]man-whisper/i.test(rest))
        violations.push(path + ":" + (index + 1));
    });
  }
  expect(violations).toEqual([]);
});

test("the Windows signing description is a single product-name argument", () => {
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  const { cmd, args } = config.bundle.windows.signCommand;
  expect(cmd).toBe("trusted-signing-cli");
  expect(args.slice(-3)).toEqual(["-d", config.productName, "%1"]);
});

test("documentation and diagrams use the current product name", () => {
  const files = Bun.spawnSync([
    "git",
    "ls-files",
    "-z",
    "*.md",
    "*.svg",
    "site/index.html",
  ]);
  expect(files.exitCode).toBe(0);
  const outdated = files.stdout
    .toString()
    .split("\0")
    .filter(Boolean)
    .filter((path) => {
      return /h[eu]man[ ._-]*whisper/i.test(readFileSync(path, "utf8"));
    });
  expect(outdated).toEqual([]);
});

test("both build guides provide a working clone command", () => {
  for (const path of ["README.md", "BUILD.md"]) {
    expect(readFileSync(path, "utf8")).toContain(
      "git clone https://github.com/hadhwaryu/whisperpace.git",
    );
  }
});
