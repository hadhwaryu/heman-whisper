import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

test("review guides, diagrams and tour when Mac defaults change", () => {
  const settings = readFileSync("src-tauri/src/settings.rs", "utf8");
  expect(settings).toContain('const MAC_LIGHT_SHORTCUT: &str = "ctrl";');
  expect(settings).toContain('const MAC_SMART_SHORTCUT: &str = "option";');
  expect(settings).toContain("Profile::Fresh => MAC_LIGHT_SHORTCUT");
  expect(settings).toContain("Profile::Fresh => MAC_SMART_SHORTCUT");
});

test("Mac guides teach both new shortcuts and switching within one draft", () => {
  for (const path of ["README.md", "site/index.html"]) {
    const text = readFileSync(path, "utf8")
      .replace(/<[^>]+>/g, "")
      .replace(/\s+/g, " ");
    expect(text).not.toContain("Option + Command");
    expect(text).toMatch(/Light Cleanup.{0,100}\bControl\b/);
    expect(text).toMatch(/Smart Cleanup.{0,100}\bOption\b/);
    expect(text).toMatch(/other key to switch modes/i);
    expect(text).toMatch(/whole draft.*paste once/i);
    expect(text).not.toMatch(/other key to paste/i);
    expect(text).not.toMatch(/wait for Listening/i);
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
  expect(alt).toMatch(/tap Control.*Light.*tap Option.*Smart/i);
  expect(alt).toMatch(/same key again/i);
  expect(alt).not.toMatch(/Shift|hold/i);
  expect(intro).toContain("**Light");
  expect(intro).toContain("**Smart");
});

test("all Mac diagrams match the guide, including accessible labels", () => {
  for (const name of [
    "first-dictation",
    "local-dictation",
    "dictation-architecture",
    "developer-architecture",
  ]) {
    const svg = readFileSync(`assets/diagrams/${name}.svg`, "utf8");
    expect(svg).toContain("Control");
    expect(svg).toContain("Option");
    if (name === "local-dictation" || name === "dictation-architecture") {
      expect(svg).toContain("other key to switch");
      expect(svg).toContain("paste once");
      expect(svg).not.toContain("other key to paste");
    }
    expect(svg).not.toMatch(
      /\bCommand\b|Wait for Listening|Speak after Listening/,
    );
  }
});

test("the Mac guide shows native keys and expanded illustrations", () => {
  const page = readFileSync("README.md", "utf8");
  expect(page).not.toMatch(
    /(?:option|command)\s*\+\s*(?:shift\s*\+\s*)?space/i,
  );
  for (const file of [
    "dictation.gif",
    "native-models.png",
    "first-dictation.svg",
    "live-preview.svg",
    "cleanup-paths.svg",
    "developer-architecture.svg",
  ]) {
    const panel = page
      .split("<details open>")
      .slice(1)
      .find((part) => part.split("</details>")[0].includes(file));
    expect(panel).toBeDefined();
  }
  for (const name of ["beta", "license", "mac"]) {
    const svg = readFileSync(`assets/diagrams/badge-${name}.svg`, "utf8");
    expect(svg).toContain("<path");
    expect(svg).toContain("<title");
  }
});

test("Live guides keep editing in the destination and show both cleanup modes", () => {
  for (const file of [
    "README.md",
    "site/index.html",
    "assets/diagrams/live-preview.svg",
  ]) {
    const text = readFileSync(file, "utf8").replace(/\s+/g, " ");
    expect(text).toMatch(/Live.{0,50}read-only/i);
    expect(text).toMatch(/edit.{0,40}(your app|TextEdit)/i);
    expect(text).not.toMatch(
      /edited in live|live-correction|live_edit|editable-live|correct-a-word-while-you-speak/i,
    );
  }
  const cleanup = readFileSync("assets/diagrams/cleanup-paths.svg", "utf8");
  expect(cleanup).toMatch(/Light.*Smart/i);
  expect(cleanup).toContain("Check the original field");
  expect(cleanup).not.toMatch(/skip both|unedited|edited in live/i);
});
