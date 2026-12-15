import { expect, test, type Page } from "@playwright/test";

async function openHistory(
  page: Page,
  state: "empty" | "saved" | "delayed" | "load-failed",
) {
  await page.addInitScript((initialState) => {
    let state = initialState;
    const callbacks: ((event: unknown) => void)[] = [];
    const entry = {
      id: 4,
      file_name: "recording.wav",
      timestamp: 1765000000,
      saved: false,
      title: "Dictation",
      transcription_text: "The service times out after fifteen seconds.",
      source_name: null,
    };
    Object.assign(window, {
      __TAURI_OS_PLUGIN_INTERNALS__: { platform: "linux", os_type: "linux" },
      __TAURI_INTERNALS__: {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main" },
        },
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn),
        invoke: async (
          command: string,
          args?: {
            enabled?: boolean;
            limit?: number;
            event?: string;
            handler?: number;
          },
        ) => {
          switch (command) {
            case "plugin:event|listen":
              if (args?.event === "history-update-payload" && args.handler) {
                const callback = callbacks[args.handler - 1];
                window.addEventListener("new-history", () => {
                  const payload = {
                    action: "added",
                    entry: {
                      ...entry,
                      id: 5,
                      transcription_text: "Newest dictation.",
                    },
                  };
                  callback({ payload });
                  callback({ payload });
                  callback({
                    payload: {
                      action: "updated",
                      entry: {
                        ...entry,
                        transcription_text: "Updated dictation.",
                      },
                    },
                  });
                });
                window.addEventListener("failed-prune", () =>
                  callback({ payload: { action: "cleanup_pending" } }),
                );
                window.addEventListener("failed-unlink", () =>
                  callback({
                    payload: {
                      action: "deleted",
                      id: 4,
                      cleanup_pending: true,
                    },
                  }),
                );
              }
              return args?.handler;
            case "set_history_capture":
              localStorage.setItem(
                "history-paused-test",
                String(!args?.enabled),
              );
              if (
                args?.enabled &&
                localStorage.getItem("history-limit-test") === null
              ) {
                localStorage.setItem("history-limit-test", "50");
              }
              return null;
            case "update_history_limit":
              localStorage.setItem("history-limit-test", String(args?.limit));
              return null;
            case "get_app_settings":
              return {
                onboarding_completed: true,
                history_limit: Number(
                  localStorage.getItem("history-limit-test") ?? 0,
                ),
                history_paused:
                  localStorage.getItem("history-paused-test") === "true",
                recording_retention_period: "preserve_limit",
              };
            case "get_history_entries":
              if (state === "delayed") {
                document.body.dataset.waiting = "yes";
                await new Promise<void>((resolve) =>
                  window.addEventListener("release-history", () => resolve(), {
                    once: true,
                  }),
                );
                return { entries: [entry], has_more: false };
              }
              if (
                state === "load-failed" &&
                document.body.dataset.historyRetry !== "true"
              ) {
                throw new Error("Test load failure");
              }
              return {
                entries: state === "saved" ? [entry] : [],
                has_more: false,
              };
            case "delete_history_entry":
              state = "empty";
              return null;
            default:
              return [];
          }
        },
      },
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
    });
  }, state);
  await page.goto("/");
  const direct = page
    .getByRole("navigation", { name: "Workspace" })
    .getByRole("button", { name: "History", exact: true });
  if (await direct.count()) {
    await direct.click();
  } else {
    await page
      .getByRole("button", { name: "Preferences", exact: true })
      .click();
    await page.getByRole("button", { name: "History", exact: true }).click();
  }
  await expect(
    page.getByRole("heading", { name: "History", level: 1 }),
  ).toBeVisible();
}

test("history off explains the retention policy without hiding file transcription", async ({
  page,
}) => {
  await openHistory(page, "empty");
  await expect(page.getByText("History off", { exact: true })).toBeVisible();
  await expect(page.getByText(/New dictation is not saved/)).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Transcribe File" }),
  ).toBeEnabled();
});

test("entry deletion starts on Cancel and preserves keyboard focus", async ({
  page,
}) => {
  await openHistory(page, "saved");
  const deleteButton = page.getByRole("button", { name: "Delete entry" });
  await page.setViewportSize({ width: 720, height: 600 });
  await expect(deleteButton).toBeInViewport();
  const target = await deleteButton.boundingBox();
  expect(target?.width).toBeGreaterThanOrEqual(44);
  expect(target?.height).toBeGreaterThanOrEqual(44);
  const transcript = page.getByText(
    "The service times out after fifteen seconds.",
  );
  await deleteButton.click();
  const dialog = page.getByRole("dialog", {
    name: "Delete this history entry?",
  });
  await expect(dialog).toHaveAccessibleDescription(
    "This removes the transcript and its local recording.",
  );
  const cancel = dialog.getByRole("button", { name: "Cancel", exact: true });
  await expect(cancel).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(
    dialog.getByRole("button", { name: "Delete entry" }),
  ).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(cancel).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(deleteButton).toBeFocused();
  await expect(transcript).toBeVisible();
  await deleteButton.click();
  await dialog.getByRole("button", { name: "Delete entry" }).click();
  await expect(transcript).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "History", level: 1 }),
  ).toBeFocused();
});

test("loading history has a recovery action", async ({ page }) => {
  await openHistory(page, "load-failed");
  await expect(
    page.getByRole("alert").filter({ hasText: "Could not load history." }),
  ).toBeVisible();
  await page.evaluate(() => {
    document.body.dataset.historyRetry = "true";
  });
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByText("History off", { exact: true })).toBeVisible();
});

test("History offers its own recording toggle and entry limit", async ({
  page,
}) => {
  await openHistory(page, "empty");
  await expect(
    page.getByRole("checkbox", { name: "Save new dictation" }),
  ).not.toBeChecked();
  await expect(
    page.getByRole("spinbutton", { name: "Entries to keep" }),
  ).toBeVisible();
});

test("History pauses without clearing entries and confirms a reduced limit", async ({
  page,
}) => {
  await openHistory(page, "saved");
  const toggle = page.getByRole("checkbox", { name: "Save new dictation" });
  const count = page.getByRole("spinbutton", { name: "Entries to keep" });
  await toggle.press("Space");
  await expect(count).toHaveValue("50");
  await count.fill("25");
  await page.getByRole("button", { name: "Apply limit" }).click();
  const prompt = page.getByRole("dialog", {
    name: "Reduce the history limit?",
  });
  await expect(prompt.getByRole("button", { name: "Cancel" })).toBeFocused();
  await prompt.getByRole("button", { name: "Apply limit" }).click();
  await expect(count).toHaveValue("25");
  await toggle.press("Space");
  await expect(count).toBeDisabled();
  await expect(
    page.getByText("The service times out after fifteen seconds."),
  ).toBeVisible();
  await toggle.press("Space");
  await expect(count).toHaveValue("25");
});

test("History confirms copying an entry while saving is paused", async ({
  page,
}) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async (text: string) => {
          document.body.dataset.copied = text;
        },
      },
    });
  });
  await openHistory(page, "saved");
  const copy = page.getByRole("button", {
    name: "Copy transcription to clipboard",
  });
  await expect(copy).toBeInViewport({ ratio: 1 });
  await copy.press("Enter");
  await expect(page.locator("body")).toHaveAttribute(
    "data-copied",
    "The service times out after fifteen seconds.",
  );
  await expect(page.getByRole("article").getByRole("status")).toHaveText(
    "Copied",
    { timeout: 1500 },
  );
});

test("History reports clipboard failure and leaves the transcript available", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async () => {
          throw new Error("Clipboard unavailable");
        },
      },
    });
  });
  await openHistory(page, "saved");
  await page
    .getByRole("button", { name: "Copy transcription to clipboard" })
    .click();
  await expect(
    page
      .locator("div[data-notices]")
      .getByText("Failed to copy transcription to clipboard."),
  ).toBeVisible();
  await expect(page.getByRole("article").getByRole("status")).toBeEmpty();
  await expect(
    page.getByText("The service times out after fifteen seconds."),
  ).toBeVisible();
});

test("failed unlink warns while History is open", async ({ page }) => {
  await openHistory(page, "saved");
  const entry = page.getByText("The service times out after fifteen seconds.");
  await expect(entry).toBeVisible();
  await page.evaluate(() => window.dispatchEvent(new Event("failed-unlink")));
  await expect(entry).toHaveCount(0);
  await expect(
    page.getByText(/Some local audio could not be removed/),
  ).toBeVisible();
});

test("failed prune warns without deleting a History row", async ({ page }) => {
  await openHistory(page, "saved");
  const entry = page.getByText("The service times out after fifteen seconds.");
  await expect(entry).toBeVisible();
  await page.evaluate(() => window.dispatchEvent(new Event("failed-prune")));
  await expect(
    page.getByText(/Some local audio could not be removed/),
  ).toBeVisible();
  await expect(entry).toBeVisible();
});

test("delayed first page reconciles replayed additions and updates", async ({
  page,
}) => {
  await openHistory(page, "delayed");
  await expect(page.locator("body")).toHaveAttribute("data-waiting", "yes");
  await page.evaluate(() => {
    window.dispatchEvent(new Event("new-history"));
    window.dispatchEvent(new Event("release-history"));
  });
  await expect(page.getByText("Updated dictation.")).toBeVisible({
    timeout: 2500,
  });
  await expect(page.getByText("Newest dictation.")).toHaveCount(1);
  await expect(page.getByRole("article")).toHaveCount(2);
});
