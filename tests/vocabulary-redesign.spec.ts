import { expect, test } from "@playwright/test";

test("Vocabulary validates, saves, and removes normalized phrases", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.assign(window, {
      __TAURI_OS_PLUGIN_INTERNALS__: { platform: "linux", os_type: "linux" },
      __TAURI_INTERNALS__: {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main" },
        },
        transformCallback: () => 1,
        invoke: async (command: string, args?: { words?: string[] }) => {
          switch (command) {
            case "get_app_settings":
              return {
                onboarding_completed: true,
                custom_words: JSON.parse(
                  localStorage.getItem("vocabulary-test-words") ?? "[]",
                ),
              };
            case "update_custom_words":
              localStorage.setItem(
                "vocabulary-test-words",
                JSON.stringify(args?.words),
              );
              return null;
            case "get_current_model":
              return "";
            default:
              return [];
          }
        },
      },
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
    });
  });
  await page.goto("/");
  const vocabulary = page.getByRole("button", {
    name: "Vocabulary",
    exact: true,
  });
  await vocabulary.click();
  const field = page.getByRole("textbox", { name: "Word or phrase" });
  const empty = page.getByText("No words or phrases yet.");
  await expect(empty).toBeVisible();

  await field.fill("a".repeat(51));
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(
    page.getByRole("button", { name: "Add", exact: true }),
  ).toBeDisabled();

  await field.fill("  <Project>  Aurora  ");
  await field.press("Enter");
  const remove = page.getByRole("button", { name: "Remove Project Aurora" });
  await expect(remove).toBeVisible();
  await page.setViewportSize({ width: 720, height: 600 });
  await expect(remove).toBeInViewport();
  const target = await remove.boundingBox();
  expect(target?.width).toBeGreaterThanOrEqual(44);
  expect(target?.height).toBeGreaterThanOrEqual(44);
  await expect(field).toHaveValue("");

  await field.fill(" Project  Aurora ");
  await field.press("Enter");
  await expect(field).toHaveAccessibleDescription(/already exists/);
  await expect(remove).toHaveCount(1);
  await field.fill("Another name");
  await expect(field).not.toHaveAttribute("aria-invalid", "true");

  await page.reload();
  await vocabulary.click();
  await expect(remove).toBeVisible();
  await remove.click();
  await expect(empty).toBeVisible();
  await expect(field).toBeFocused();
});
