import { test, expect, type Page } from "@playwright/test";

test.describe("Heman Whisper", () => {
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
) {
  await page.addInitScript(
    ({
      onboardingCompleted,
      os,
      showReleaseNotes,
      installedModel,
      interruptedDownload,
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
              case "change_audio_feedback_setting":
                localStorage.setItem(
                  "test-audio-feedback",
                  String(args?.enabled === true),
                );
                return null;
              case "get_app_settings":
                return {
                  audio_feedback:
                    localStorage.getItem("test-audio-feedback") === "true",
                  onboarding_completed: onboardingCompleted,
                  selected_model: installedModel ? model.id : "",
                  post_process_enabled: installedModel,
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
                    transcribe: { current_binding: "ctrl+shift+space" },
                    transcribe_with_post_process: {
                      current_binding: "ctrl+alt+space",
                    },
                  },
                  custom_words: [],
                };
              case "plugin:app|version":
                return "0.10.3";
              case "get_available_models":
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
                return false;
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
  ).toContainText("Raw");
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
  await expect(progress.getByText("Try dictation")).toBeVisible();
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

test("Dictate offers an editable practice surface with actual shortcut labels", async ({
  page,
}) => {
  await mockDesktop(page, true, "linux", false, true);
  await page.goto("/");
  await expect(
    page.getByRole("textbox", { name: "Practice transcript" }),
  ).toBeEditable();
  await expect(
    page.getByRole("group", { name: "Dictation shortcuts" }),
  ).toContainText("Ctrl");
  await page.getByRole("button", { name: "Focus transcript" }).click();
  await expect(
    page.getByRole("textbox", { name: "Practice transcript" }),
  ).toBeFocused();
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
  await page.getByRole("button", { name: "Smart", exact: true }).click();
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

test("setup identifies Heman Whisper and explains why each permission is needed", async ({
  page,
}) => {
  await mockDesktop(page, false, "macos");
  await page.setViewportSize({ width: 720, height: 600 });
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Allow access to dictate" }),
  ).toBeVisible();
  await expect(
    page.getByRole("banner").getByText("Heman Whisper", { exact: true }),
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

test("setup resumes with a ready model and opens Dictate after the review", async ({
  page,
}) => {
  await mockDesktop(page, false, "linux", false, true, true);
  await page.goto("/");
  const transcript = page.getByRole("textbox", { name: "Practice transcript" });
  await expect(transcript).toBeFocused();
  await transcript.fill("Sample practice text.");
  await page.getByRole("button", { name: "Skip practice" }).click();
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
  ).toBeEmpty();
});

test("green brand renders in the browser and in both appearances", async ({
  page,
}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  const logo = page.locator(".workspace-brand img");
  await expect(logo).toBeVisible();
  await expect(logo).toHaveAttribute("src", "/heman-whisper-green.png");
  await expect(page.locator('link[rel="icon"]')).toHaveAttribute(
    "href",
    "/heman-whisper-green.png",
  );
  await expect
    .poll(() => logo.evaluate((image: HTMLImageElement) => image.naturalWidth))
    .toBe(1024);
  for (const [mode, accent] of [
    ["light", "#216646"],
    ["dark", "#a1dbba"],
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
