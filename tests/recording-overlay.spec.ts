import { expect, test, type Page } from "@playwright/test";

async function openOverlay(page: Page) {
  await page.addInitScript(() => {
    let send: ((value: [string, string]) => void) | undefined;
    Object.assign(window, {
      __TAURI_OS_PLUGIN_INTERNALS__: { platform: "macos", os_type: "macos" },
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (
          command: string,
          args: { channel: { onmessage: (value: [string, string]) => void } },
        ) => {
          if (command === "subscribe_overlay") {
            send = args.channel.onmessage;
            return;
          }
          if (command === "get_app_settings") {
            document.documentElement.dataset.settingsDenied = "true";
            throw new Error("Unavailable in overlay");
          }
          if (command === "overlay_preferences") {
            return [localStorage.getItem("test-language") ?? "en", "light"];
          }
          if (command === "cancel_operation") {
            dispatchEvent(new Event("overlay-test-cancel"));
          }
          return null;
        },
      },
      overlayListenersReady: () => Boolean(send),
      emitOverlay: (event: string, payload: unknown) => {
        send?.([event, JSON.stringify(payload ?? null)]);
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
  test(`${state} acknowledges the shortcut immediately and identifies Smart Cleanup`, async ({
    page,
  }) => {
    await page.setViewportSize({
      width: state === "recording" ? 266 : 400,
      height: 120,
    });
    await openOverlay(page);
    await emit(page, "show-overlay", { state, withAi: true, position: "top" });
    await expect(page.getByRole("status")).toHaveText("SMART");
    await expect(page.locator(".scard")).toBeVisible();
    await expect(page.locator(".ov-stage")).toHaveClass(/\btop\b/);
    await expect(page.locator(".stimer")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Cancel" })).toBeDisabled();

    await emit(page, "recording-ready");
    await expect(page.getByRole("status")).toHaveText("SMART Listening");
    await expect(page.locator(".scard")).toHaveCSS("opacity", "1");
    await expect(page.locator(".stimer")).toHaveText(/^00:00\.\d$/);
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
    await expect(page.getByRole("status")).toHaveText("LIGHT Listening");
    await expect(page.locator(".scard")).not.toHaveCSS(
      "background-image",
      aiBackground,
    );
    await expect(page.locator(".ov-stage")).toHaveClass(/\bbottom\b/);
  });
}

for (const state of ["recording", "streaming"]) {
  test(`${state} measures silence from readiness and catches up after a delay`, async ({
    page,
  }) => {
    await page.clock.install({ time: new Date("2026-01-01T00:00:00Z") });
    await openOverlay(page);
    await page.clock.pauseAt(new Date("2026-01-01T00:01:00Z"));
    const show = () =>
      emit(page, "show-overlay", { state, withAi: false, position: "bottom" });
    const timer = page.locator(".stimer");
    await show();
    await page.clock.runFor(1200);
    await expect(timer).toHaveCount(0);
    await emit(page, "recording-ready");
    await expect(timer).toHaveText("00:00.0", { timeout: 1000 });
    await page.clock.runFor(99);
    await expect(timer).toHaveText("00:00.0");
    await page.clock.runFor(1);
    await expect(timer).toHaveText("00:00.1");
    await page.clock.runFor(900);
    await expect(timer).toHaveText("00:01.0");
    await page.clock.fastForward(10240);
    await expect(timer).toHaveText("00:11.2");
    await page.clock.runFor(48760);
    await expect(timer).toHaveText("01:00.0");
  });
}

for (const state of ["recording", "streaming"]) {
  test(`${state} retires the timer on finish and dismissal`, async ({
    page,
  }) => {
    await page.clock.install({ time: new Date("2026-01-01T00:00:00Z") });
    await openOverlay(page);
    await page.clock.pauseAt(new Date("2026-01-01T00:01:00Z"));
    // A hidden DOM alone cannot tell us if the refresh loop is still running.
    const pending = await page.evaluateHandle(() => {
      const timers = new Set<number>();
      const browser: Window = window;
      const schedule = browser.setTimeout.bind(window);
      const cancel = browser.clearTimeout.bind(window);
      browser.setTimeout = (callback, delay, ...args) => {
        if (typeof callback !== "function" || delay !== 100)
          return schedule(callback, delay, ...args);
        const id = schedule(() => {
          timers.delete(id);
          callback(...args);
        }, delay);
        timers.add(id);
        return id;
      };
      browser.clearTimeout = (id) => {
        if (id !== undefined) timers.delete(id);
        cancel(id);
      };
      return timers;
    });
    const activeTimers = () => pending.evaluate((timers) => timers.size);
    const timer = page.locator(".stimer");
    const start = async () => {
      await emit(page, "show-overlay", {
        state,
        withAi: false,
        position: "bottom",
      });
      await expect(timer).toHaveCount(0);
      await emit(page, "recording-ready");
      await expect(timer).toHaveText("00:00.0");
      await page.clock.fastForward(1200);
      await expect(timer).toHaveText("00:01.2");
      await expect.poll(activeTimers).toBe(1);
    };
    await start();
    if (state === "streaming") {
      await emit(page, "stream-phase-event", {
        phase: "working",
        kind: "polishing",
      });
    } else {
      await emit(page, "show-overlay", {
        state: "transcribing",
        position: "bottom",
      });
    }
    await expect(timer).toHaveCount(0);
    await expect.poll(activeTimers).toBe(0);
    await start();
    await page.getByRole("button", { name: "Cancel" }).click();
    await emit(page, "hide-overlay");
    await emit(page, "recording-ready");
    await page.clock.fastForward(500);
    await expect(timer).toHaveCount(0);
    await expect.poll(activeTimers).toBe(0);
    await start();
  });
}

for (const state of ["recording", "streaming"]) {
  test(`${state} shows held and hands-free gestures across cleanup switches`, async ({
    page,
  }) => {
    await page.setViewportSize({
      width: state === "recording" ? 266 : 400,
      height: 120,
    });
    await openOverlay(page);
    const phase = (phase: string) =>
      emit(page, "recording-state-event", { phase });
    const show = () =>
      emit(page, "show-overlay", { state, withAi: false, position: "top" });
    await phase("started");
    await show();
    await emit(page, "recording-ready");
    const status = page.getByRole("status");
    await expect(status).toContainText("Holding");
    await phase("locked");
    await emit(page, "upgrade-cleanup", true);
    await expect(status).toContainText("Hands-free");
    await expect(status).toContainText("SMART");
    await expect(status).toContainText("Listening");
    expect(
      await status.evaluate(
        (el) =>
          el.scrollWidth <= el.clientWidth &&
          el.scrollHeight <= el.clientHeight,
      ),
    ).toBe(true);
    await phase("cancelled");
    await emit(page, "hide-overlay");
    await show();
    await phase("started");
    await emit(page, "recording-ready");
    await expect(status).toContainText("Holding");
    await phase("stopped");
    await expect(status).not.toContainText("Holding");
    // Toggle or a fast tap can lock before the native window is shown.
    await phase("started");
    await phase("locked");
    await show();
    await emit(page, "recording-ready");
    await expect(status).toContainText("Hands-free");
    await phase("cancelled");
    await expect(status).not.toContainText("Hands-free");
  });
}

test("show refreshes language with full settings denied", async ({ page }) => {
  await openOverlay(page);
  const show = () =>
    emit(page, "show-overlay", {
      state: "recording",
      withAi: false,
      position: "top",
    });
  await show();
  await expect(page.getByRole("button", { name: "Cancel" })).toBeVisible();
  await emit(page, "hide-overlay");
  await page.evaluate(() => localStorage.setItem("test-language", "fr"));
  await show();
  await expect(page.getByRole("button", { name: "Annuler" })).toBeVisible({
    timeout: 2000,
  });
  await expect(page.locator("html")).not.toHaveAttribute(
    "data-settings-denied",
    "true",
  );
});

for (const state of ["recording", "streaming"]) {
  test(
    state + " limit warning belongs only to the active take",
    async ({ page }) => {
      await openOverlay(page);
      const start = async (session: number) => {
        await emit(page, "show-overlay", {
          state,
          session,
          withAi: false,
          position: "top",
        });
        await emit(page, "recording-ready");
      };
      const label = page.getByRole("status");
      await start(42);
      await emit(page, "recording-limit-warning", 42);
      await expect(label).toContainText("1 min left");
      await start(43);
      await expect(label).toContainText("Listening", { timeout: 1000 });
      await emit(page, "recording-limit-warning", 42);
      await expect(label).toContainText("Listening");
      await emit(page, "recording-limit-warning", 43);
      await expect(label).toContainText("1 min left");
    },
  );
}
