import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("review guides, diagrams and tour when Mac defaults change", () => {
  const settings = readFileSync("src-tauri/src/settings.rs", "utf8");
  expect(settings).toMatch(
    /#\[cfg\(target_os = "macos"\)\]\s*let default_shortcut = "option";/,
  );
  expect(settings).toContain(
    'const MAC_SMART_SHORTCUT: &str = "option+command";',
  );
  for (const path of ["README.md", "site/index.html"]) {
    const text = readFileSync(path, "utf8")
      .replace(/<[^>]+>/g, "")
      .replace(/\s+/g, " ");
    expect(text).toContain("Option + Command");
    expect(text).toMatch(/custom.{0,80}Command|Command.{0,80}custom/i);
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
