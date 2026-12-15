import { expect, test, type Page } from "@playwright/test";

async function openOverlay(page: Page, stallSettings = false) {
  await page.addInitScript((stallSettings) => {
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
            if (stallSettings) return new Promise(() => {});
            return { app_language: "en" };
          }
          if (command === "begin_live_edit")
            return document.body.dataset.finished ? 43 : 42;
          if (command === "finish_live_edit") {
            document.body.dataset.finished = JSON.stringify(args);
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
  }, stallSettings);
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

async function showOverlay(page: Page, state: string, withAi = false) {
  await emit(page, "show-overlay", { state, withAi, position: "bottom" });
}

test("compact overlay reflects microphone, processing, and error phases", async ({
  page,
}) => {
  await page.setViewportSize({ width: 266, height: 50 });
  await openOverlay(page);
  await showOverlay(page, "recording");
  await expect(page.getByRole("status")).toHaveText("LIGHT");

  await emit(page, "recording-ready");
  await expect(page.getByRole("status")).toHaveText("LIGHT Listening");
  await emit(page, "mic-level", Array(16).fill(1));
  await expect(page.locator(".swave i").first()).not.toHaveCSS("height", "3px");
  await expect(page.locator(".scard")).toBeInViewport();

  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.locator("body")).toHaveAttribute(
    "data-cancel-requested",
    "true",
  );

  await showOverlay(page, "transcribing");
  await expect(page.getByRole("status")).toHaveText("Transcribing...");
  await showOverlay(page, "processing");
  await expect(page.getByRole("status")).toHaveText("Cleaning up…");

  await emit(page, "overlay-notice", {
    code: "MicPermissionDenied",
    level: "error",
  });
  await showOverlay(page, "notice");
  await expect(page.getByRole("status")).toHaveText("Microphone Access Denied");
  await expect(page.locator(".scard")).toBeInViewport();
});

test("cleanup failure identifies Light Cleanup fallback", async ({ page }) => {
  await openOverlay(page);
  await showOverlay(page, "recording", true);
  await emit(page, "overlay-notice", {
    code: "PostProcessFailed",
    level: "warning",
  });
  await showOverlay(page, "notice");
  await expect(page.getByRole("status")).toHaveText("Used Light Cleanup");
});

test("live overlay retains the transcript when finishing", async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 120 });
  await openOverlay(page);
  await showOverlay(page, "streaming");
  await expect(page.getByRole("status")).toHaveText("LIGHT");
  await emit(page, "recording-ready");
  await emit(page, "stream-text-event", {
    committed: "The kitchen timer",
    tentative: "is fifteen minutes.",
  });
  await expect(page.locator(".stext")).toContainText(
    "The kitchen timer is fifteen minutes.",
  );
  await emit(page, "stream-phase-event", {
    phase: "working",
    kind: "polishing",
  });
  await expect(page.getByRole("status")).toHaveText("Cleaning up…");
  await expect(page.locator(".stext")).toContainText(
    "The kitchen timer is fifteen minutes.",
  );
  await expect(page.locator(".scard")).toBeInViewport();
});

test("the overlay responds before settings resolve and identifies Smart Cleanup", async ({
  page,
}) => {
  await page.setViewportSize({ width: 266, height: 50 });
  await openOverlay(page, true);
  await showOverlay(page, "recording");
  await expect(page.getByRole("status")).toHaveText("LIGHT");

  await showOverlay(page, "recording", true);
  await expect(page.getByRole("status")).toHaveText("SMART");
  await expect(page.locator(".stimer")).toHaveCount(0);

  await emit(page, "recording-ready");
  await expect(page.getByRole("status")).toHaveText("SMART Listening");
  const aiBackground = await page
    .locator(".scard")
    .evaluate((card) => getComputedStyle(card).backgroundColor);
  await expect(page.locator(".stimer")).toHaveText(/^00:00\.\d$/);

  await showOverlay(page, "recording", false);
  await emit(page, "recording-ready");
  await expect(page.getByRole("status")).toHaveText("LIGHT Listening");
  await expect(page.locator(".scard")).not.toHaveCSS(
    "background-color",
    aiBackground,
  );
});

for (const state of ["recording", "streaming"]) {
  test(`${state} keeps the timer quiet and controls steady across rollovers`, async ({
    page,
  }) => {
    await page.setViewportSize({
      width: state === "recording" ? 266 : 400,
      height: 120,
    });
    await page.clock.install({ time: new Date("2026-01-01T00:00:00Z") });
    await openOverlay(page);
    await page.clock.pauseAt(new Date("2026-01-01T00:01:00Z"));
    await showOverlay(page, state, true);
    await emit(page, "recording-ready");
    const timer = page.getByRole("timer");
    await expect(timer).toHaveAttribute("aria-live", "off", { timeout: 1000 });
    const styles = await timer.evaluate((el) =>
      Array.from(el.children, (child) => {
        const style = getComputedStyle(child);
        return {
          weight: Number(style.fontWeight),
          size: parseFloat(style.fontSize),
        };
      }),
    );
    expect(styles[1].weight).toBeGreaterThan(styles[0].weight);
    expect(styles[2].size).toBeLessThan(styles[1].size);
    const positions = () =>
      page
        .locator(".swave, .sx")
        .evaluateAll((nodes) =>
          nodes.map((node) => (node as HTMLElement).offsetLeft),
        );
    const initial = await positions();
    for (const [ms, display] of [
      [9900, "00:09.9"],
      [100, "00:10.0"],
      [49900, "00:59.9"],
      [100, "01:00.0"],
    ] as const) {
      await page.clock.fastForward(ms);
      await expect(timer).toHaveText(display);
      expect(await positions()).toEqual(initial);
    }
  });
}

for (const colorScheme of ["light", "dark"] as const) {
  test(`compact ${colorScheme} overlay keeps a readable status and accessible cancel target`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    await page.setViewportSize({ width: 266, height: 50 });
    await openOverlay(page);
    await showOverlay(page, "recording", true);
    await expect(page.locator(".swave i").first()).toHaveCSS(
      "animation-name",
      "none",
    );
    await emit(page, "recording-ready");
    await expect(page.getByRole("status")).toHaveText("SMART Listening");
    const cancel = page.getByRole("button", { name: "Cancel", exact: true });
    const badge = page.locator(".smode");
    await expect(badge).toHaveText("SMART");
    await expect(badge).toHaveCSS("font-weight", "800");
    await expect(badge).toBeInViewport({ ratio: 1 });
    const bounds = await cancel.boundingBox();
    expect(bounds?.width).toBeGreaterThanOrEqual(32);
    expect(bounds?.height).toBeGreaterThanOrEqual(32);
    await expect(cancel).toBeInViewport({ ratio: 1 });
    const label = page.locator(".swork-label");
    expect(await label.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(
      true,
    );
    await showOverlay(page, "processing");
    await expect(page.getByRole("status")).toHaveText("Refining…");
    await expect(page.locator(".sspinner")).toHaveCSS("animation-name", "none");
  });
}

for (const state of ["recording", "streaming"]) {
  test(`${state} shows real input only and retires the meter on cancel`, async ({
    page,
  }) => {
    await page.setViewportSize(
      state === "recording"
        ? { width: 266, height: 50 }
        : { width: 400, height: 120 },
    );
    await openOverlay(page);
    await expect(page.getByRole("status")).toHaveCount(0);
    await showOverlay(page, state);
    const bar = page.locator(".swave i").first();
    await expect(bar).toHaveCSS("animation-name", "none", { timeout: 1000 });
    await emit(page, "recording-ready");
    await expect(bar).toHaveCSS("height", "3px");
    await expect(bar).toHaveCSS("background-color", "rgb(95, 232, 198)");
    await expect(page.locator(".scard")).toHaveCSS(
      "background-color",
      "rgb(20, 47, 61)",
    );
    if (state === "streaming") {
      await emit(page, "stream-text-event", {
        committed: "Synthetic text. ".repeat(24),
        tentative: "",
      });
      await expect(page.locator(".scard.open")).toBeInViewport({ ratio: 1 });
    }
    await page.getByRole("button", { name: "Cancel" }).click();
    await expect(page.getByRole("status")).toHaveText("Cancelling…");
    await expect(page.getByRole("timer")).toHaveCount(0);
    await expect(bar).toHaveCount(0);
    await emit(page, "hide-overlay");
    await expect(page.getByRole("status")).toHaveCount(0);
    await showOverlay(page, state);
    await expect(page.getByRole("status")).toHaveText("LIGHT");
  });

  test(`${state} upgrades to Smart without restarting the timer`, async ({
    page,
  }) => {
    await page.clock.install({ time: new Date("2026-01-01T00:00:00Z") });
    await openOverlay(page);
    await page.clock.pauseAt(new Date("2026-01-01T00:01:00Z"));
    await showOverlay(page, state);
    await emit(page, "recording-ready");
    await page.clock.runFor(1300);
    await expect(page.getByRole("status")).toHaveText("LIGHT Listening");
    const wave = page.locator(".swave i").first();
    const green = await wave.evaluate(
      (el) => getComputedStyle(el).backgroundColor,
    );
    if (state === "streaming") {
      await emit(page, "stream-text-event", {
        committed: "Keep this draft",
        tentative: " visible",
      });
    }
    await emit(page, "upgrade-cleanup", true);
    await expect(page.getByRole("status")).toHaveText("SMART Listening");
    await emit(page, "upgrade-cleanup", false);
    await expect(page.getByRole("status")).toHaveText("LIGHT Listening");
    await expect(page.getByRole("timer")).toHaveText("00:01.3");
    if (state === "streaming") {
      await expect(page.locator(".scard")).toContainText(
        "Keep this draft visible",
      );
    }
    await emit(page, "upgrade-cleanup", true);
    await expect(page.getByRole("status")).toHaveText("SMART Listening");
    await expect(page.getByRole("timer")).toHaveText("00:01.3");
    await expect(wave).not.toHaveCSS("background-color", green);
    if (state === "streaming") {
      await emit(page, "stream-phase-event", {
        phase: "working",
        kind: "polishing",
      });
    } else {
      await showOverlay(page, "transcribing");
      await showOverlay(page, "processing");
    }
    await expect(page.getByRole("status")).toHaveText("Refining…");
    await showOverlay(page, state);
    await emit(page, "recording-ready");
    await expect(page.getByRole("status")).toHaveText("LIGHT Listening");
  });
}

for (const smart of [false, true]) {
  for (const state of ["recording", "streaming"] as const) {
    test(`${state} keeps ${smart ? "Smart" : "Light"} still across microphone startup`, async ({
      page,
    }) => {
      await page.setViewportSize({
        width: state === "recording" ? 266 : 400,
        height: 120,
      });
      await openOverlay(page);
      await showOverlay(page, "recording", smart);
      const mode = smart ? "SMART" : "LIGHT";
      const positions = () =>
        page.locator(".smode, .swave, .sx").evaluateAll((nodes) =>
          nodes.map((node) => {
            const { x, y } = node.getBoundingClientRect();
            return [x, y];
          }),
        );
      const before = await positions();
      expect(before).toHaveLength(3);
      await expect(page.getByRole("status")).toHaveText(mode);
      await showOverlay(page, state, smart);
      await expect(page.getByRole("timer")).toHaveCount(0);
      await emit(page, "recording-ready");
      await expect(page.getByRole("status")).toHaveText(mode + " Listening");
      expect(await positions()).toEqual(before);
    });
  }
}

async function openEditor(page: Page) {
  await page.setViewportSize({ width: 400, height: 120 });
  await openOverlay(page);
  await showOverlay(page, "streaming", true);
  await emit(page, "recording-ready");
  await emit(page, "stream-text-event", {
    committed: "use Angular",
    tentative: "today",
  });
  const editor = page.getByRole("textbox");
  await expect(editor).toHaveValue("use Angular today", { timeout: 1500 });
  await expect(editor).not.toBeFocused();
  return editor;
}

test("Live editor keeps mid-sentence changes through speech and finalization", async ({
  page,
}) => {
  const editor = await openEditor(page);
  await editor.click();
  await editor.evaluate((el: HTMLTextAreaElement) =>
    el.setSelectionRange(4, 11),
  );
  await editor.press("Backspace");
  await expect(editor).toHaveValue("use  today");
  await editor.press("Meta+z");
  await expect(editor).toHaveValue("use Angular today");
  await editor.press("Meta+Shift+z");
  await expect(editor).toHaveValue("use  today");
  await emit(page, "stream-text-event", {
    committed: "use Angular today",
    tentative: "React",
  });
  await expect(editor).toHaveValue("use React today");
  await expect(editor).toBeFocused();
  await expect(page.getByRole("status")).toContainText("Edited");
  await emit(page, "live-edit-finish", {
    id: 42,
    raw: "use Angular today React",
  });
  await expect(page.locator("body")).toHaveAttribute(
    "data-finished",
    JSON.stringify({ id: 42, text: "use React today" }),
  );
  await expect(editor).not.toBeFocused();
});

test("Live editor protects delete-all on split and resets for the next recording", async ({
  page,
}) => {
  const editor = await openEditor(page);
  await editor.selectText();
  await editor.press("Backspace");
  await expect(editor).toHaveValue("");
  await expect(editor).toBeFocused();
  await showOverlay(page, "recording");
  await emit(page, "live-edit-finish", { id: 42, raw: "use Angular today" });
  await expect(page.locator("body")).toHaveAttribute(
    "data-finished",
    JSON.stringify({ id: 42, text: "" }),
  );
  await emit(page, "hide-overlay");
  await showOverlay(page, "streaming");
  await emit(page, "stream-text-event", { committed: "fresh", tentative: "" });
  await expect(editor).toHaveValue("fresh");
  await editor.click();
  await emit(page, "live-edit-finish", { id: 43, raw: "Fresh." });
  await expect(page.locator("body")).toHaveAttribute(
    "data-finished",
    JSON.stringify({ id: 43, text: null }),
  );
});

test("late replies cannot freeze a new Live transcript", async ({ page }) => {
  const editor = await openEditor(page);
  await emit(page, "live-edit-finish", { id: 41, raw: "stale" });
  await emit(page, "stream-text-event", {
    committed: "current",
    tentative: "",
  });
  await expect(editor).toHaveValue("current", { timeout: 1000 });
  await editor.click();
  await expect(editor).toBeEditable();
});

for (const position of ["top", "bottom"]) {
  test(
    "Live ending survives immediate hide and stale events at " + position,
    async ({ page }) => {
      await page.setViewportSize({ width: 400, height: 120 });
      await page.emulateMedia({ reducedMotion: "reduce" });
      await openOverlay(page);
      const show = (session: number) =>
        emit(page, "show-overlay", {
          session,
          state: "streaming",
          position,
          withAi: false,
        });
      await show(1);
      await emit(page, "stream-phase-event", {
        phase: "working",
        kind: "transcribing",
      });
      await emit(page, "live-ending", {
        session: 1,
        text: "Order forty seven",
      });
      await emit(page, "stream-text-event", {
        session: 1,
        committed: "Order",
        tentative: "",
      });
      await emit(page, "hide-overlay");
      expect(await page.locator(".committed").textContent()).toContain(
        "forty seven",
      );
      expect(
        await page
          .locator(".scard")
          .evaluate((el) => getComputedStyle(el).opacity),
      ).toBe("1");
      await show(2);
      await emit(page, "live-ending", { session: 1, text: "stale" });
      await emit(page, "recording-ready");
      await emit(page, "stream-text-event", {
        session: 2,
        committed: "word ".repeat(80),
        tentative: "more",
      });
      await emit(page, "stream-text-event", {
        session: 1,
        committed: "stale",
        tentative: "",
      });
      const cap = page.locator(".stext-cap");
      await expect(page.locator(".committed")).not.toContainText("stale");
      await expect(page.locator(".live-listening")).toHaveCount(1);
      await expect
        .poll(() =>
          cap.evaluate(
            (el) =>
              parseFloat(getComputedStyle(el).height) /
              parseFloat(getComputedStyle(el).lineHeight),
          ),
        )
        .toBeCloseTo(2, 1);
      await cap.evaluate((el) => (el.scrollTop = 0));
      await emit(page, "stream-phase-event", {
        phase: "working",
        kind: "polishing",
      });
      await emit(page, "live-ending", {
        session: 2,
        text: "word ".repeat(80) + "last",
      });
      await expect(page.locator(".committed")).toContainText("last");
      await expect
        .poll(() =>
          cap.evaluate(
            (el) => el.scrollHeight - el.scrollTop - el.clientHeight,
          ),
        )
        .toBeLessThan(2);
      await expect(page.locator(".live-listening")).toHaveCount(0);
      await expect(page.locator(".live-working")).toHaveCSS(
        "animation-name",
        "none",
      );
    },
  );
}
