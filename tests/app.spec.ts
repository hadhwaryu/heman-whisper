import { test, expect, type Page } from "@playwright/test";

test.describe("WhisperPace", () => {
  test("dev server responds", async ({ page }) => {
    // Just verify the dev server is running and responds
    const response = await page.goto("/");
    expect(response?.status()).toBe(200);
  });

  test("page has html structure", async ({ page }) => {
    await page.goto("/");

    // Verify basic HTML structure exists
    const html = await page.content();
    expect(html).toContain("<html");
    expect(html).toContain("<body");
  });
});

async function mockDesktop(
  page: Page,
  onboardingCompleted: boolean,
  os = "linux",
  showReleaseNotes = false,
  installedModel = false,
  interruptedDownload = false,
  mode:
    | "both"
    | "conflict"
    | "left-overlap"
    | "right-overlap"
    | "opposite"
    | "legacy"
    | "smart"
    | "none"
    | "primary"
    | "plain" = "both",
) {
  await page.addInitScript(
    ({
      onboardingCompleted,
      os,
      showReleaseNotes,
      installedModel,
      interruptedDownload,
      mode,
    }) => {
      const model = {
        id: "local-model",
        name: "Local Model",
        filename: "local-model.bin",
        source: { Url: { url: "https://example.test/model", sha256: null } },
        is_custom: true,
        is_downloaded: true,
        is_downloading: false,
        size_mb: 50,
        supported_languages: ["en"],
      };
      const catalogPick = "parakeet-unified-en-0.6b";
      if (interruptedDownload && !localStorage.getItem("handy.onboarding")) {
        localStorage.setItem(
          "handy.onboarding",
          JSON.stringify({
            step: "demo",
            languages: ["en"],
            downloadId: catalogPick,
            modelId: catalogPick,
          }),
        );
      }
      Object.assign(window, {
        __TAURI_OS_PLUGIN_INTERNALS__: { platform: os, os_type: os },
        __TAURI_INTERNALS__: {
          metadata: {
            currentWindow: { label: "main" },
            currentWebview: { label: "main" },
          },
          transformCallback: () => 1,
          invoke: async (command: string, args?: { enabled?: boolean }) => {
            switch (command) {
              case "update_history_limit":
              case "update_recording_retention_period":
                if (localStorage.getItem("fail-privacy")) {
                  return Promise.reject("save failed");
                }
                return null;
              case "change_audio_feedback_setting":
                localStorage.setItem(
                  "test-audio-feedback",
                  String(args?.enabled === true),
                );
                return null;
              case "get_history_entries":
                return { entries: [], has_more: false, cleanup_pending: false };
              case "get_app_settings":
                return {
                  keyboard_implementation:
                    os === "macos" ? "handy_keys" : "tauri",
                  audio_feedback:
                    localStorage.getItem("test-audio-feedback") === "true",
                  onboarding_completed: onboardingCompleted,
                  history_limit: os === "macos" ? 50 : undefined,
                  recording_retention_period: "preserve_limit",
                  history_paused: sessionStorage.getItem("paused") === "yes",
                  selected_model: installedModel ? model.id : "",
                  post_process_enabled: installedModel && mode !== "plain",
                  post_process_provider_id: "custom",
                  post_process_providers: [
                    {
                      id: "custom",
                      label: "Local provider",
                      base_url: "http://127.0.0.1:11434/v1",
                    },
                  ],
                  show_whats_new_on_update: showReleaseNotes,
                  whats_new_last_seen_version: "0.9.7",
                  bindings: {
                    transcribe: {
                      current_binding:
                        mode === "opposite"
                          ? "ctrl_left"
                          : mode === "smart" || mode === "none"
                            ? ""
                            : os === "macos"
                              ? "ctrl"
                              : "ctrl+shift+space",
                    },
                    transcribe_raw: {
                      current_binding:
                        mode === "legacy" ? "ctrl+alt+space" : "",
                    },
                    transcribe_with_post_process: {
                      current_binding:
                        mode === "left-overlap"
                          ? "ctrl_left"
                          : mode === "right-overlap" || mode === "opposite"
                            ? "ctrl_right"
                            : mode === "conflict"
                              ? "shift+ctrl+space"
                              : mode === "smart" || mode === "both"
                                ? os === "macos"
                                  ? "option"
                                  : "ctrl+alt+space"
                                : "",
                    },
                  },
                  custom_words: [],
                };
              case "plugin:app|version":
                return "0.10.3";
              case "get_available_models":
                if (sessionStorage.getItem("modelsOffline"))
                  throw new Error("Unavailable");

                if (interruptedDownload)
                  return [
                    {
                      ...model,
                      id: catalogPick,
                      source: {
                        HuggingFace: {
                          repo_id:
                            "handy-computer/parakeet-unified-en-0.6b-gguf",
                        },
                      },
                      is_custom: false,
                      is_downloaded: installedModel,
                    },
                  ];
                return installedModel ? [model] : [];
              case "download_model":
                document.body.dataset.downloadRetried = "true";
                throw new Error("Mock download failure");
              case "get_current_model":
                return installedModel
                  ? interruptedDownload
                    ? catalogPick
                    : model.id
                  : "";
              case "delete_model":
                throw new Error("Unexpected model deletion");
              case "plugin:macos-permissions|check_microphone_permission":
              case "plugin:macos-permissions|check_accessibility_permission":
                if (sessionStorage.getItem("accessUnknown"))
                  throw new Error("Unavailable");
                return sessionStorage.getItem("grant") === "yes";
              case "initialize_enigo":
                if (sessionStorage.getItem("delayInput")) {
                  await new Promise<void>((resolve) => {
                    (window as any).rejectInput = resolve;
                  });
                  throw "Input unavailable";
                }
                return null;
              default:
                return [];
            }
          },
        },
        __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
      });
    },
    {
      onboardingCompleted,
      os,
      showReleaseNotes,
      installedModel,
      interruptedDownload,
      mode,
    },
  );
}

test("returning users open Dictate and can reach vocabulary and model setup", async ({
  page,
}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Dictate" })).toBeVisible();
  await expect(
    page.getByRole("group", { name: "Dictation shortcuts" }),
  ).toContainText("Light Cleanup");
  await expect(page.locator(".dictate-keybar kbd")).toHaveCount(0);
  await page.getByRole("button", { name: "Set up a model" }).click();
  await expect(
    page.getByRole("button", { name: "Models", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await page.getByRole("button", { name: "Vocabulary", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Vocabulary" })).toBeVisible();
});

test("first run starts with access when macOS permissions are missing", async ({
  page,
}) => {
  await mockDesktop(page, false, "macos");
  await page.goto("/");
  const progress = page.getByRole("list", { name: "Setup progress" });
  await expect(progress.getByText("Allow access")).toHaveAttribute(
    "aria-current",
    "step",
  );
  await expect(progress.getByText("Set up speech recognition")).toBeVisible();
  await expect(progress.getByText("Review setup")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Continue", exact: true }),
  ).toBeDisabled();
});

test("release notes have a primary action and can be dismissed from the keyboard", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", true);
  await page.goto("/");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  const done = dialog.getByRole("button", { name: "Done" });
  const close = dialog.getByRole("button", { name: "Close" });
  await expect(done).toBeVisible();
  await expect(dialog).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(done).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(close).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("model deletion starts on Cancel and Escape returns focus to the trigger", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  await expect(page.getByText("Ready to dictate")).toBeVisible();
  await expect(
    page.getByRole("group", { name: "Dictation shortcuts" }),
  ).toContainText("Smart");
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  await page.getByRole("button", { name: "Models", exact: true }).click();
  const trigger = page.getByRole("button", { name: "Delete Local Model" });
  await trigger.click();
  const dialog = page.getByRole("dialog", { name: "Delete Local Model" });
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(trigger).toBeFocused();
  await expect(trigger).toBeVisible();
});

test("returning Mac users with missing access go straight to recovery", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos");
  await page.goto("/");
  await expect(
    page.getByRole("button", { name: "Continue", exact: true }),
  ).toBeDisabled();
  await expect(page.getByRole("heading", { name: "Dictate" })).toHaveCount(0);
});

test("setup resumes an interrupted legacy download and offers retry", async ({
  page,
}) => {
  await mockDesktop(page, false, "linux", false, false, true);
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Set up speech recognition" }),
  ).toBeVisible();
  await expect(
    page.getByRole("group", { name: /stopped downloading/ }),
  ).toContainText("Retry picks up where it stopped");
  const retry = page.getByRole("button", { name: "Try again" });
  await retry.click();
  await expect(page.locator("body")).toHaveAttribute(
    "data-download-retried",
    "true",
  );
  await expect(retry).toBeVisible();
  await page.reload();
  await expect(retry).toBeVisible();
});

test("Dictate shows destination guidance and shortcuts without an editor", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  await expect(
    page.getByRole("group", { name: "Dictation shortcuts" }),
  ).toContainText("Ctrl");
  await expect(page.locator("main textarea")).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: /Focus transcript|^Clear$/ }),
  ).toHaveCount(0);
  await expect(page.getByText(/Place your cursor/)).toBeInViewport({
    ratio: 1,
  });
  await expect(page.locator(".dictate-keybar")).toBeInViewport({ ratio: 1 });
});

test("Speech & sound is the default Preferences panel", async ({ page }) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Speech & sound", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("navigation", { name: "Preference categories" }),
  ).toBeVisible();
});

test("sound settings are saved through the existing desktop command", async ({
  page,
}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  const preferences = page.getByRole("button", {
    name: "Preferences",
    exact: true,
  });
  await preferences.click();
  const feedback = page.getByRole("checkbox", { name: "Audio Feedback" });
  const volume = page.getByRole("slider", { name: "Volume" });
  await expect(volume).toBeDisabled();
  await feedback.focus();
  await page.keyboard.press("Space");
  await expect(feedback).toBeChecked();
  await expect(volume).toBeEnabled();
  await page.reload();
  await preferences.click();
  await expect(feedback).toBeChecked();
});

test("preferences expose distinct insertion, privacy, and language pages", async ({
  page,
}) => {
  await mockDesktop(page, true);
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  const pages = page.getByRole("navigation", { name: "Preference categories" });
  await pages.getByRole("button", { name: "Insertion", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Insertion", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Paste Method" }),
  ).toBeVisible();
  await pages.getByRole("button", { name: "Privacy", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Privacy", level: 1 }),
  ).toBeVisible();
  await pages.getByRole("button", { name: "Languages", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Languages", level: 1 }),
  ).toBeVisible();
});

test("Smart settings label fields and fit the minimum window", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  await page
    .getByRole("button", { name: "Smart Cleanup", exact: true })
    .click();
  for (const field of [
    page.getByRole("textbox", { name: "Base URL", exact: true }),
    page.getByLabel("API Key", { exact: true }),
    page.getByRole("combobox", { name: "Model", exact: true }),
  ]) {
    await expect(field).toBeVisible();
    const box = await field.boundingBox();
    expect(box!.x + box!.width).toBeLessThanOrEqual(720);
  }
});

test("setup identifies WhisperPace and explains why each permission is needed", async ({
  page,
}) => {
  await mockDesktop(page, false, "macos");
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Allow access to dictate" }),
  ).toBeVisible();
  await expect(
    page.getByRole("banner").getByText("WhisperPace", { exact: true }),
  ).toBeVisible();
  await expect(
    page.getByText(/briefly activate the microphone/i),
  ).toBeVisible();
  const access = page.getByRole("list", { name: "Required access" });
  await expect(access.getByText("Microphone", { exact: true })).toBeVisible();
  await expect(
    access.getByText("Accessibility", { exact: true }),
  ).toBeVisible();
  await expect(
    access.getByRole("button", { name: "Allow" }).first(),
  ).toBeEnabled();
  await expect(
    access.getByRole("button", { name: "Allow" }).last(),
  ).toBeDisabled();
});

test("returning setup shows a recovery-specific heading", async ({ page }) => {
  await mockDesktop(page, true, "macos");
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Restore dictation access" }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Continue", exact: true }),
  ).toBeDisabled();
});

test("Mac setup reviews shortcuts and explains local history before dictation", async ({
  page,
}) => {
  await mockDesktop(page, false, "macos", false, true, true);
  await page.addInitScript(() => sessionStorage.setItem("grant", "yes"));
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  await expect(page.locator(".setup-summary kbd")).toHaveText([
    "Control",
    "Option",
  ]);
  const notice = page.getByText(/audio and transcripts on this Mac/i);
  await expect(notice).toBeInViewport({ ratio: 1 });
  await expect(notice).toContainText("History → Save new dictation");
  await page.evaluate(() => sessionStorage.setItem("paused", "yes"));
  await page.reload();
  await expect(page.getByText("History off", { exact: true })).toBeVisible();
  await expect(notice).toHaveCount(0);
});

test("setup resumes with a ready model and opens Dictate after the review", async ({
  page,
}) => {
  await mockDesktop(page, false, "linux", false, true, true);
  await page.goto("/");
  await expect(page.getByText("Skip practice")).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "You're all set" }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Parakeet Unified English 0.6B" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Open Dictate" }).click();
  await expect(
    page.getByRole("heading", { name: "Dictate", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("textbox", { name: "Practice transcript" }),
  ).toHaveCount(0);
});

test("green brand renders in the browser and in both appearances", async ({
  page,
}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  const logo = page.locator(".workspace-brand img");
  await expect(logo).toBeVisible();
  await expect(logo).toHaveAttribute("src", "/whisperpace-green.png");
  await expect(page.locator('link[rel="icon"]')).toHaveAttribute(
    "href",
    "/whisperpace-green.png",
  );
  await expect
    .poll(() => logo.evaluate((image: HTMLImageElement) => image.naturalWidth))
    .toBe(1024);
  for (const [mode, accent] of [
    ["light", "#006951"],
    ["dark", "#69e3bb"],
  ]) {
    await page
      .locator("html")
      .evaluate(
        (element, theme) => element.setAttribute("data-theme", theme),
        mode,
      );
    const actual = await page
      .locator("html")
      .evaluate((element) =>
        getComputedStyle(element)
          .getPropertyValue("--instrument-accent")
          .trim(),
      );
    expect(actual).toBe(accent);
  }
});

test("setup keeps all steps aligned and permission controls reachable at minimum size", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 720, height: 600 });
  await mockDesktop(page, false, "macos");
  await page.goto("/");
  const progress = page.getByRole("list", { name: "Setup progress" });
  await expect(progress).toBeVisible();
  const steps = await progress.getByRole("listitem").all();
  expect(steps).toHaveLength(3);
  const boxes = await Promise.all(steps.map((step) => step.boundingBox()));
  for (const box of boxes) {
    expect(box!.width).toBeCloseTo(boxes[0]!.width, 0);
    expect(box!.y).toEqual(boxes[0]!.y);
  }
  const allow = page.getByRole("button", { name: "Allow", exact: true });
  await expect(allow.first()).toBeInViewport({ ratio: 1 });
  await expect(allow.last()).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("button", { name: "Continue" })).toBeInViewport({
    ratio: 1,
  });
});

test("release dialog keeps a large keyboard-accessible close target", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", true);
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  const dialog = page.getByRole("dialog");
  const close = dialog.getByRole("button", { name: "Close" });
  await expect(close).toBeInViewport({ ratio: 1 });
  const box = await close.boundingBox();
  expect(box!.width).toBeGreaterThanOrEqual(44);
  expect(box!.height).toBeGreaterThanOrEqual(44);
  await page.keyboard.press("Tab");
  await expect(close).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
});

test("workspace switches from a compact header to a keyboard-accessible rail", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.goto("/");
  const nav = page.locator(".workspace-nav");
  await expect(nav).toBeVisible();
  for (const width of [720, 1440]) {
    await page.setViewportSize({ width, height: width === 720 ? 600 : 900 });

    await expect(nav).toHaveCSS(
      "flex-direction",
      width === 720 ? "row" : "column",
      { timeout: 1000 },
    );
    const selected = nav.locator('[aria-current="page"]');
    await selected.focus();
    await page.keyboard.press("Tab");
    await expect(nav.getByRole("button", { name: "Vocabulary" })).toBeFocused();
    await expect(nav.getByRole("button").last()).toBeInViewport();
  }
});

test("first setup goes from model selection to review without recording", async ({
  page,
}) => {
  await mockDesktop(page, false, "macos", false, true, true);
  await page.addInitScript(() => {
    sessionStorage.setItem("grant", "yes");
    localStorage.setItem(
      "handy.onboarding",
      JSON.stringify({ step: "welcome", languages: ["en"] }),
    );
  });
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  const proceed = page.getByRole("button", { name: "Continue", exact: true });
  await expect(
    page.getByRole("heading", { name: "Choose your spoken languages" }),
  ).toBeVisible();
  await proceed.click();
  await expect(
    page.getByText("Parakeet Unified English 0.6B").first(),
  ).toBeVisible();
  await proceed.click();
  const open = page.getByRole("button", { name: "Open Dictate" });
  await expect(open).toBeInViewport({ ratio: 1 });
  await expect(
    page.getByText("Light Cleanup", { exact: true }),
  ).toBeInViewport();
  await expect(
    page.getByText("Smart Cleanup", { exact: true }),
  ).toBeInViewport();
  await expect(
    page.getByRole("textbox", { name: "Practice transcript" }),
  ).toHaveCount(0);
  await open.click();
  await expect(page.getByText("Ready to dictate")).toBeVisible();
});

test("saved practice resumes at review with editable shortcut and Back to model", async ({
  page,
}) => {
  await mockDesktop(page, false, "linux", false, true, true);
  await page.addInitScript(() =>
    localStorage.setItem(
      "handy.onboarding",
      JSON.stringify({
        step: "try",
        languages: ["en"],
        downloadId: "parakeet-unified-en-0.6b",
        modelId: "parakeet-unified-en-0.6b",
      }),
    ),
  );
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "You're all set" }),
  ).toBeVisible({ timeout: 3000 });
  await expect(page.locator("textarea")).toHaveCount(0);
  await expect(page.getByText("Review setup")).toHaveAttribute(
    "aria-current",
    "step",
  );
  await page.getByRole("button", { name: "Change", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Open Dictate" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Open Dictate" }),
  ).toBeEnabled();
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await expect(page.getByRole("button", { name: "Open Dictate" })).toHaveCount(
    0,
  );
  await expect(page.getByText("Set up speech recognition")).toHaveAttribute(
    "aria-current",
    "step",
  );
});

test("preference selection has a visible current marker", async ({ page }) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  await expect(
    page.locator('.workspace-subnav [aria-current="page"]'),
  ).toHaveCSS("border-inline-start-width", "3px", { timeout: 1200 });
});

for (const mode of [
  "both",
  "legacy",
  "smart",
  "none",
  "primary",
  "plain",
] as const) {
  test("Dictate reflects configured shortcuts: " + mode, async ({ page }) => {
    await mockDesktop(page, true, "linux", false, true, false, mode);
    await page.goto("/");
    const keys = page.locator(".dictate-keybar");
    await expect(page.locator(".dictate-readiness")).toHaveAttribute(
      "data-ready",
      String(mode !== "none"),
    );
    await expect(keys.locator("kbd")).toHaveCount(
      mode === "none" ? 0 : mode === "both" ? 2 : 1,
    );
    if (mode === "smart" || mode === "both")
      await expect(keys).toContainText("Smart Cleanup");
    if (mode !== "smart" && mode !== "none")
      await expect(keys).toContainText("Light Cleanup");
    await expect(keys).not.toContainText("Raw");
  });
}

test("dark workspace keeps long RTL navigation reachable", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark", reducedMotion: "reduce" });
  await mockDesktop(page, true, "linux", false, true);
  await page.goto("/");
  await expect(page.locator(".dictate-keybar kbd").first()).toBeVisible();
  await expect(page.locator(".dictate-keybar kbd").first()).toHaveCSS(
    "background-color",
    "rgb(16, 35, 45)",
  );
  await page.setViewportSize({ width: 720, height: 600 });
  await page
    .locator(".instrument-workspace")
    .evaluate((el) => el.setAttribute("dir", "rtl"));
  await page
    .locator(".workspace-nav button")
    .last()
    .evaluate((el) => el.append(" إعدادات التطبيق المتقدمة"));
  await expect(page.locator(".workspace-nav button").last()).toBeInViewport({
    ratio: 1,
  });
  await expect(page.locator(".dictate-keybar")).toBeInViewport();
});

test("shortcut settings explain the new roles even when legacy cleanup was off", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true, false, "plain");
  await page.addInitScript(() => sessionStorage.setItem("grant", "yes"));
  await page.goto("/");
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  await page.getByRole("button", { name: "Shortcuts", exact: true }).click();
  await expect(
    page.getByRole("button", { name: /Reset.*Light Cleanup/ }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: /Reset.*Smart Cleanup/ }),
  ).toBeVisible();
  await expect(page.getByText(/press Shift during/i)).toBeVisible();
  await expect(
    page.getByText("Hold to record or tap to toggle", { exact: true }),
  ).toBeVisible();
});

test("shortcut settings flag overlapping migrated shortcuts regardless of order", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true, false, "conflict");
  await page.goto("/");
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  await page.getByRole("button", { name: "Shortcuts", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("different shortcuts");
});

for (const mode of ["left-overlap", "right-overlap", "opposite"] as const) {
  test(
    "shortcut settings detect physical overlap: " + mode,
    async ({ page }) => {
      await mockDesktop(page, true, "macos", false, true, false, mode);
      await page.addInitScript(() => sessionStorage.setItem("grant", "yes"));
      await page.goto("/");
      await page
        .getByRole("button", { name: "Preferences", exact: true })
        .click();
      await page
        .getByRole("button", { name: "Shortcuts", exact: true })
        .click();
      await expect(
        page.getByRole("heading", { name: "Shortcuts", exact: true }),
      ).toBeVisible();
      await expect(
        page.getByRole("alert").filter({ hasText: "different shortcuts" }),
      ).toHaveCount(mode === "opposite" ? 0 : 1);
    },
  );
}

test("missing shortcut opens the shortcut preferences", async ({ page }) => {
  await mockDesktop(page, true, "linux", false, true, false, "none");
  await page.goto("/");
  await page
    .getByRole("button", { name: "Shortcuts", exact: true })
    .click({ timeout: 1800 });
  await expect(
    page.getByRole("heading", { name: "Shortcuts", level: 1 }),
  ).toBeVisible();
});

test("model check failure prioritizes retry and recovers", async ({ page }) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.addInitScript(() =>
    sessionStorage.setItem("modelsOffline", "yes"),
  );
  await page.goto("/");
  const retry = page.getByRole("button", { name: "Try again" });
  await expect(retry).toBeVisible();
  await expect(page.locator(".dictate-keybar kbd")).toHaveCount(0, {
    timeout: 1000,
  });
  await expect(
    page.getByRole("button", { name: "Focus transcript" }),
  ).toHaveCount(0);
  await page.evaluate(() => sessionStorage.removeItem("modelsOffline"));
  await retry.click();
  await expect(page.locator(".dictate-keybar kbd")).toHaveCount(2);
  await expect(page.locator(".dictate-readiness")).toHaveText(
    "Ready to dictate",
  );
});

test("unverified permissions offer access review even with a model", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true);
  await page.addInitScript(() =>
    sessionStorage.setItem("accessUnknown", "yes"),
  );
  await page.goto("/");
  await expect(page.locator(".dictate-readiness")).toHaveAttribute(
    "data-ready",
    "false",
  );
  await page.getByRole("button", { name: "Review access" }).click();
  await expect(
    page.getByRole("heading", { name: "Restore dictation access" }),
  ).toBeVisible();
});

test("returning Mac user can grant access externally and input is ready before Continue", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true);
  await page.goto("/");
  const next = page.getByRole("button", { name: "Continue", exact: true });
  await expect(next).toBeDisabled();
  await page.evaluate(() => {
    const bridge = (window as any).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (cmd: string, args: unknown) => {
      if (cmd.includes("macos-permissions|check_")) return true;
      if (cmd === "initialize_enigo") {
        document.body.dataset.input = "starting";
        await new Promise<void>((resolve) => {
          (window as any).finishInput = resolve;
        });
        document.body.dataset.input = "ready";
        return null;
      }
      if (cmd === "initialize_shortcuts") {
        document.body.dataset.keys = document.body.dataset.input;
        return null;
      }
      return original(cmd, args);
    };
    window.dispatchEvent(new Event("focus"));
  });
  await expect(page.locator("body")).toHaveAttribute("data-input", "starting");
  await expect(next).toBeDisabled();
  await page.evaluate(() => (window as any).finishInput());
  await expect(next).toBeEnabled();
  await expect(page.locator("body")).toHaveAttribute("data-keys", "ready");
});

test("Mac input startup waits for readiness and recovers on retry", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true);
  await page.addInitScript(() => {
    sessionStorage.setItem("grant", "yes");
    sessionStorage.setItem("delayInput", "yes");
  });
  await page.goto("/");
  await page.waitForFunction(() => !!(window as any).rejectInput);
  await expect(page.getByText("Ready to dictate")).toHaveCount(0);
  await page.evaluate(() => {
    sessionStorage.removeItem("delayInput");
    (window as any).rejectInput();
  });
  await page
    .getByRole("button", { name: "Review access" })
    .click({ timeout: 4000 });
  await page.getByRole("button", { name: "Continue", exact: true }).click();
  await expect(page.getByText("Ready to dictate")).toBeVisible();
});

for (const returning of [false, true]) {
  test(
    "desktop setup remains centered for " +
      (returning ? "recovery" : "first launch"),
    async ({ page }) => {
      await page.setViewportSize({ width: 1440, height: 900 });
      await mockDesktop(page, returning, "macos", false, true);
      await page.goto("/");
      const frame = page.locator(".setup-frame");
      await expect(frame).toBeVisible();
      const box = await frame.boundingBox();
      expect(box!.width).toBeGreaterThan(500);
      expect(Math.abs(box!.x + box!.width / 2 - 720)).toBeLessThan(4);
    },
  );
}

test("Mac shortcut labels fit on one line at the default size", async ({
  page,
}) => {
  await page.setViewportSize({ width: 900, height: 600 });
  await mockDesktop(page, true, "macos", false, true);
  await page.addInitScript(() => sessionStorage.setItem("grant", "yes"));
  await page.goto("/");
  const rows = page.locator(".dictate-keybar > span");
  await expect(rows).toHaveCount(2);
  for (const row of await rows.all()) {
    const lines = await row.evaluate((el) => {
      const range = document.createRange();
      range.selectNodeContents(el.querySelector(".voice-mode")!.firstChild!);
      return range.getClientRects().length;
    });
    expect(lines).toBe(1);
  }
});

test("Dictate aligns shortcut rows even with long bindings", async ({
  page,
}) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await mockDesktop(page, true, "linux", false, true);
  await page.goto("/");
  const keys = page.locator(".dictate-keybar kbd");
  await expect(keys).toHaveCount(2);
  const first = await keys.first().boundingBox();
  const second = await keys.last().boundingBox();
  expect(second!.x).toBeCloseTo(first!.x, 0);
  expect(second!.y).toBeGreaterThan(first!.y + first!.height);
  await keys
    .last()
    .evaluate(
      (el) =>
        (el.textContent =
          "Control + Option + Shift + Command + ArrowDown".repeat(3)),
    );
  await expect(keys.last()).toBeInViewport({ ratio: 1 });
  expect(
    await keys.last().evaluate((el) => el.scrollWidth <= el.clientWidth),
  ).toBe(true);
});

test("Dictate keeps history status in the footer without moving readiness", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.goto("/");
  const heading = page.getByText("Ready to dictate");
  await expect(heading).toBeVisible();
  const before = await heading.boundingBox();
  await page.evaluate(() => sessionStorage.setItem("paused", "yes"));
  await page.reload();
  await expect(page.getByText("History off", { exact: true })).toBeVisible();
  expect(
    await page.getByRole("contentinfo").getByText("History off").count(),
  ).toBe(1);
  expect((await heading.boundingBox())!.y).toBeCloseTo(before!.y, 0);
  await page
    .getByRole("button", { name: "Vocabulary", exact: true })
    .click({ timeout: 1500 });
  await expect(page.getByText("History off", { exact: true })).toHaveCount(0);
});
test("Mac Voice score shows Light before Smart and the bound modifiers", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true);
  await page.addInitScript(() => sessionStorage.setItem("grant", "yes"));
  await page.setViewportSize({ width: 900, height: 600 });
  await page.goto("/");
  await expect(page.getByText("Ready to dictate")).toBeVisible();
  const rows = page
    .getByRole("group", { name: "Dictation shortcuts" })
    .locator(":scope > span");
  await expect(rows.first()).toContainText("Light");
  await expect(rows.first().locator("kbd")).toHaveText("Control");
  await expect(rows.last()).toContainText("Smart");
  await expect(rows.last().locator("kbd")).toHaveText("Option");
  await expect(page.locator(".voice-wave")).toBeVisible();
  await expect(rows.last()).toBeInViewport({ ratio: 1 });
  await page.getByRole("button", { name: "History", exact: true }).click();
  await expect(
    page.getByRole("checkbox", { name: "Save new dictation" }),
  ).toBeChecked();
  await expect(
    page.getByRole("spinbutton", { name: "Entries to keep" }),
  ).toHaveValue("50");
});

test("Voice score follows live levels and reports cancellation and failure", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.addInitScript(() => {
    const api = (window as any).__TAURI_INTERNALS__;
    if (!api) return;
    const invoke = api.invoke;
    const callbacks = new Map<number, (event: unknown) => void>();
    const handlers = new Map<string, number>();
    let id = 0;
    api.transformCallback = (fn: (event: unknown) => void) => {
      callbacks.set(++id, fn);
      return id;
    };
    api.invoke = (cmd: string, args: any) => {
      if (cmd === "plugin:event|listen") {
        handlers.set(args.event, args.handler);
        return Promise.resolve(args.handler);
      }
      return invoke(cmd, args);
    };
    (window as any).sendVoice = (event: string, payload: unknown) =>
      callbacks.get(handlers.get(event)!)?.({ payload, event });
  });
  await page.goto("/");
  const status = page.locator(".dictate-readiness");
  await expect(status).toHaveText("Ready to dictate");
  const phase = (phase: string) =>
    page.evaluate(
      (value) =>
        (window as any).sendVoice("recording-state-event", {
          phase: value,
          session: 2,
        }),
      phase,
    );
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  await phase("started");
  await page.getByRole("button", { name: "Dictate", exact: true }).click();
  await expect(status).toHaveText("Listening");
  await expect
    .poll(async () =>
      page.evaluate(() => {
        (window as any).sendVoice("mic-level", Array(16).fill(0.5));
        return document
          .querySelector(".voice-wave rect")
          ?.getAttribute("height");
      }),
    )
    .toBe("91");
  await page.evaluate(() => {
    (window as any).sendVoice("transcription-complete-event", {
      session: 1,
      outcome: "failed",
    });
  });
  await page.waitForFunction(
    () =>
      new Promise((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))),
      ),
  );
  await expect(status).toHaveText("Listening", { timeout: 500 });
  await phase("cancelled");
  await expect(status).toHaveText("Recording cancelled");
  await page.evaluate(() =>
    (window as any).sendVoice("recording-state-event", {
      phase: "started",
      session: 3,
    }),
  );
  await page.evaluate(() =>
    (window as any).sendVoice("recording-state-event", {
      phase: "stopped",
      session: 3,
    }),
  );
  await expect(status).toHaveAttribute("data-phase", "processing");
  await page.evaluate(() =>
    (window as any).sendVoice("transcription-complete-event", {
      session: 3,
      outcome: "failed",
    }),
  );
  await expect(status).toHaveText("Dictation failed", { timeout: 1200 });
});

for (const control of ["limit", "retention"]) {
  test(`failed privacy save restores ${control} and warns about restart`, async ({
    page,
  }) => {
    await mockDesktop(page, true, "macos", false, true);
    await page.addInitScript(() => sessionStorage.setItem("grant", "yes"));
    await page.goto("/");
    await page.evaluate(() => localStorage.setItem("fail-privacy", "1"));
    await page
      .getByRole("button", { name: "Preferences", exact: true })
      .click();
    await page.getByRole("button", { name: "Privacy", exact: true }).click();
    const limit = page.getByRole("spinbutton");
    const retention = page.getByText("Keep latest 50", { exact: true });
    if (control === "limit") {
      await limit.fill("75");
    } else {
      await retention.click();
      await page.getByText("After 3 days", { exact: true }).click();
    }
    await expect(
      page.getByRole("status").getByText(/may revert after restart/i),
    ).toBeVisible();
    await expect(limit).toHaveValue("50");
    await expect(retention).toBeVisible();
  });
}

test("draft snapshot survives late mount and expires without a clear event", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true);
  await page.addInitScript(() => {
    sessionStorage.setItem("grant", "yes");
    const api = (window as any).__TAURI_INTERNALS__;
    const invoke = api.invoke;
    const until = Date.now() + 5000;
    api.invoke = (cmd: string, args: unknown) =>
      cmd === "current_draft"
        ? Promise.resolve([
            7,
            "unconfirmed",
            "Synthetic recovery",
            Math.max(0, until - Date.now()),
          ])
        : invoke(cmd, args);
  });
  await page.goto("/");
  const preview = page.getByText("Synthetic recovery", { exact: true });
  await expect(preview).toBeVisible({ timeout: 3000 });
  await expect(preview).toHaveCount(0, { timeout: 6000 });
});

test("draft snapshot ignores stale responses and clears on cancellation", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true);
  await page.addInitScript(() => {
    sessionStorage.setItem("grant", "yes");
    const api = (window as any).__TAURI_INTERNALS__;
    const invoke = api.invoke;
    let resolveOld: (value: unknown) => void;
    let current: unknown = new Promise((resolve) => {
      resolveOld = resolve;
    });
    api.invoke = (cmd: string, args: unknown) =>
      cmd === "current_draft" ? Promise.resolve(current) : invoke(cmd, args);
    Object.assign(window, {
      updateTestDraft: (value: unknown) => {
        current = value;
        window.dispatchEvent(new Event("focus"));
        resolveOld([1, "unconfirmed", "Obsolete text", 60000]);
      },
    });
  });
  await page.goto("/");
  await expect(
    page.getByRole("group", { name: "Dictation shortcuts" }),
  ).toBeVisible();
  await page.evaluate(() =>
    (window as any).updateTestDraft([2, "unconfirmed", "Current text", 30000]),
  );
  await expect(page.getByText("Current text", { exact: true })).toBeVisible();
  await expect(page.getByText("Obsolete text", { exact: true })).toHaveCount(0);
  await page.evaluate(() => (window as any).updateTestDraft(null));
  await expect(page.locator(".draft-recovery")).toHaveCount(0);
});

test("draft snapshot never prompts after successful dispatch, including remount", async ({
  page,
}) => {
  await mockDesktop(page, true, "macos", false, true);
  await page.addInitScript(() => {
    sessionStorage.setItem("grant", "yes");
    const api = (window as any).__TAURI_INTERNALS__;
    const invoke = api.invoke;
    api.invoke = (cmd: string, args: unknown) => {
      if (cmd !== "current_draft") return invoke(cmd, args);
      document.body.dataset.snapshot = "dispatched";
      return Promise.resolve([3, "dispatched", null, 60000]);
    };
  });
  await page.goto("/");
  for (const remount of [false, true]) {
    if (remount) await page.reload();
    await expect(page.locator("body")).toHaveAttribute(
      "data-snapshot",
      "dispatched",
    );
    await expect(
      page.getByRole("group", { name: "Dictation shortcuts" }),
    ).toBeVisible();
    await expect(page.locator(".draft-recovery")).toHaveCount(0, {
      timeout: 1000,
    });
  }
});
