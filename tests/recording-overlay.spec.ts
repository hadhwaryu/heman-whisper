import { expect, test, type Page } from "@playwright/test";

async function openOverlay(page: Page) {
  await page.addInitScript(() => {
    type Handler = (event: {
      id: number;
      event: string;
      payload: unknown;
    }) => void;
    const callbacks = new Map<number, Handler>();
    const listeners = new Map<string, Set<number>>();
    let callbackId = 0;

    Object.assign(window, {
      __TAURI_OS_PLUGIN_INTERNALS__: { platform: "macos", os_type: "macos" },
      __TAURI_INTERNALS__: {
        transformCallback: (callback: Handler) => {
          callbacks.set(++callbackId, callback);
          return callbackId;
        },
        invoke: async (
          command: string,
          args: { event: string; handler: number },
        ) => {
          if (command === "plugin:event|listen") {
            const handlers = listeners.get(args.event) ?? new Set();
            handlers.add(args.handler);
            listeners.set(args.event, handlers);
            return args.handler;
          }
          if (command === "get_app_settings") {
            return new Promise(() => {});
          }
          if (command === "cancel_operation") {
            dispatchEvent(new Event("overlay-test-cancel"));
          }
          return null;
        },
      },
      __TAURI_EVENT_PLUGIN_INTERNALS__: {
        unregisterListener: (event: string, id: number) => {
          listeners.get(event)?.delete(id);
          callbacks.delete(id);
        },
      },
      overlayListenersReady: () => listeners.has("model-state-changed"),
      emitOverlay: (event: string, payload: unknown) => {
        for (const id of listeners.get(event) ?? []) {
          callbacks.get(id)?.({ id, event, payload });
        }
      },
    });
    addEventListener("overlay-test-cancel", () => {
      document.body.dataset.cancelRequested = "true";
    });
  });
  await page.goto("/src/overlay/index.html");
  await page.waitForFunction(() => {
    const desktop = window as unknown as {
      overlayListenersReady: () => boolean;
    };
    return desktop.overlayListenersReady();
  });
}

async function emit(page: Page, name: string, payload?: unknown) {
  await page.evaluate(
    ({ name, payload }) => {
      const desktop = window as unknown as {
        emitOverlay: (name: string, payload: unknown) => void;
      };
      desktop.emitOverlay(name, payload);
    },
    { name, payload },
  );
}

for (const state of ["recording", "streaming"] as const) {
  test(`${state} acknowledges the shortcut immediately and identifies AI mode`, async ({
    page,
  }) => {
    await page.setViewportSize({
      width: state === "recording" ? 266 : 400,
      height: 120,
    });
    await openOverlay(page);
    await emit(page, "show-overlay", { state, withAi: true, position: "top" });
    await expect(page.getByRole("status")).toHaveText("Opening microphone…");
    await expect(page.locator(".scard")).toBeVisible();
    await expect(page.locator(".ov-stage")).toHaveClass(/\btop\b/);
    await expect(page.locator(".stimer")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Cancel" })).toBeDisabled();

    await emit(page, "recording-ready");
    await expect(page.getByRole("status")).toHaveText("Listening with AI");
    await expect(page.locator(".scard")).toHaveCSS("opacity", "1");
    await expect(page.locator(".stimer")).toHaveText("00:00");
    const cancel = page.getByRole("button", { name: "Cancel" });
    await expect(cancel).toBeEnabled();
    await cancel.click();
    await expect(page.locator("body")).toHaveAttribute(
      "data-cancel-requested",
      "true",
    );
    expect(
      await page
        .getByRole("status")
        .evaluate((label) => label.scrollWidth <= label.clientWidth),
    ).toBe(true);
    const aiBackground = await page
      .locator(".scard")
      .evaluate((card) => getComputedStyle(card).backgroundImage);

    await emit(page, "show-overlay", {
      state,
      withAi: false,
      position: "bottom",
    });
    await emit(page, "recording-ready");
    await expect(page.getByRole("status")).toHaveText("Listening");
    await expect(page.locator(".scard")).not.toHaveCSS(
      "background-image",
      aiBackground,
    );
    await expect(page.locator(".ov-stage")).toHaveClass(/\bbottom\b/);
  });
}
