import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("review guides, diagrams and tour when Mac defaults change", () => {
  const settings = readFileSync("src-tauri/src/settings.rs", "utf8");
  expect(settings).toMatch(
    /#\[cfg\(target_os = "macos"\)\]\s*let default_shortcut = "option";/,
  );
  expect(settings).toContain('const MAC_SMART_SHORTCUT: &str = "command";');
  expect(settings).toContain("Profile::Fresh => MAC_SMART_SHORTCUT");
  for (const path of ["README.md", "site/index.html"]) {
    const text = readFileSync(path, "utf8")
      .replace(/<[^>]+>/g, "")
      .replace(/\s+/g, " ");
    expect(text).not.toContain("Option + Command");
    expect(text).toMatch(/Smart Cleanup.{0,100}\bCommand\b/);
    expect(text).toContain("Light Cleanup result");
  }
});

test("the site uses the same Dictate capture as the guide", () => {
  expect(
    readFileSync("site/assets/workspace.png").equals(
      readFileSync("docs/images/dictate-light.png"),
    ),
  ).toBe(true);
});

test("readers can see the correction without playing the tour", () => {
  const intro = readFileSync("README.md", "utf8").split(
    "## Getting started",
  )[0];
  expect(intro).toContain("prefers-reduced-motion: reduce");
  expect(intro.replace(/!\[.*?\]\(.*?\)/g, "")).toMatch(
    /^.*Smart.*Lunch on Wednesday at three\./m,
  );
});

test("the inline tour teaches direct taps for both modes", () => {
  const intro = readFileSync("README.md", "utf8").split(
    "## Getting started",
  )[0];
  const alt = intro.match(/dictation\.gif" alt="([^"]+)"/)?.[1];
  expect(alt).toMatch(/tap Option.*Light.*tap Command.*Smart/i);
  expect(alt).toMatch(/same key again/i);
  expect(alt).not.toMatch(/Shift|hold/i);
  expect(intro).toContain("**Light");
  expect(intro).toContain("**Smart");
});
