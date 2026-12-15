import { expect, test } from "@playwright/test";
import { pathToFileURL } from "node:url";

for (const width of [320, 768, 1024, 1440]) {
  test(`beta preview at ${width}px`, async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("request", (request) => {
      if (/^https?:/.test(request.url())) errors.push(request.url());
    });
    await page.setViewportSize({ width, height: 950 });
    await page.goto(pathToFileURL("site/index.html").href);
    await expect(page.getByText(/installer is coming/i)).toBeVisible();
    await expect(
      page.getByRole("link", { name: "Check releases" }),
    ).toHaveAttribute(
      "href",
      "https://github.com/hadhwaryu/heman-whisper/releases",
    );
    await expect(page.getByText("Option", { exact: true })).toBeVisible();
    await expect(page.getByText("Control", { exact: true })).toBeVisible();
    for (const [mode, key] of [
      ["Light", "Control"],
      ["Smart", "Option"],
    ]) {
      const step = page
        .locator("#setup li")
        .filter({ hasText: mode + " Cleanup" });
      await expect(step).toContainText(
        new RegExp(
          `tap\\s+${key}\\s+and\\s+(?:say|speak).*tap\\s+${key}\\s+again`,
          "is",
        ),
      );
    }
    const alternatives = page.locator("#setup details");
    await alternatives.locator("summary").press("Enter");
    await expect(alternatives).toContainText(
      /tap the other key to switch modes.*whole draft.*paste once/is,
    );
    await expect(alternatives.getByText(/release to\s+finish/)).toBeVisible();
    await expect(
      alternatives.getByText("Shift", { exact: true }),
    ).toBeVisible();
    await page.getByText("Does it remember what I said?").click();
    await expect(page.getByText(/50 unstarred dictations/)).toBeVisible();
    const fallback = page
      .locator("details")
      .filter({ hasText: "What if cleanup fails?" });
    await fallback.locator("summary").press("Enter");
    await expect(fallback.locator("p")).toBeVisible();
    await expect(fallback.locator("p")).toContainText("Light Cleanup result");
    await expect(fallback.locator("p")).not.toContainText(
      "original transcript",
    );
    const action = page.getByRole("button", { name: "Next example" });
    await action.focus();
    await page.keyboard.press("Enter");
    const result = page.locator("output");
    await expect(result).toHaveText(
      "Can you move lunch to Friday, not Thursday?",
    );
    await action.click();
    await expect(result).toHaveText("I haven’t sent the photos to Maya yet.");
    await action.click();
    await expect(result).toHaveText(
      "The cookies are ready, but don’t eat them yet.",
    );
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width);
    expect(
      await page.evaluate(() =>
        Array.from(document.images).every((img) => img.naturalWidth > 0),
      ),
    ).toBe(true);
    expect(errors).toEqual([]);
  });
}

test("phone users can reach the example and navigation immediately", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(pathToFileURL("site/index.html").href);
  const next = page.getByRole("button", { name: "Next example" });
  await expect(next).toBeInViewport({ ratio: 1 });
  const links = page.locator("header nav a");
  await expect(links.first()).toBeVisible();
  for (const link of await links.all()) {
    expect((await link.boundingBox())?.height).toBeGreaterThanOrEqual(44);
  }
});
