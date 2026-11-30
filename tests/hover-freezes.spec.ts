import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Everything that goes away by itself stands still while the mouse is on
 * it, and goes on from there (at least 1 s) when the mouse leaves. Robin,
 * 2026-11-30: "Hovering on disappearing boxes should always freeze the
 * timer." (docs/design/disappearing.md; the clock: src/lib/hoverTimer.ts,
 * src-tauri/src/hover_timer.rs). Headless, with the fake app and a fake
 * clock; the words are made up. Screenshots: test-results/hover-freezes/.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/hover-freezes";

const emit = (page: Page, event: string, payload: unknown) =>
  page.evaluate(([e, p]) => (window as any).__emit(e, p), [event, payload]);

const calls = (page: Page) =>
  page.evaluate(() => (window as any).__args as [string, any][]);

test.describe("the dictionary pill", () => {
  const showPill = async (page: Page) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      path: "/src/overlay/index.html",
    });
    await page.setViewportSize({ width: 640, height: 50 });
    await emit(page, "overlay-word", { kind: "offer", word: "Tarnisio" });
    await emit(page, "show-overlay", "word");
    await expect(page.getByTestId("word-pill")).toBeVisible();
  };
  /** The bar's share left, from its transform (1 = full). */
  const share = (page: Page) =>
    page.getByTestId("word-pill-time").evaluate((el) => {
      const m = getComputedStyle(el).transform.match(/matrix\(([^,]+)/);
      return m ? Number(m[1]) : 1;
    });

  test("its bar stands still where it was while held", async ({ page }) => {
    await showPill(page);
    // the app's clock says: held, 3 of 5 s left (overlay.rs hold_then_hide)
    await emit(page, "overlay-hold", {
      held: true,
      left_ms: 3000,
      total_ms: 5000,
    });
    const bar = page.getByTestId("word-pill-time");
    await expect(bar).toHaveAttribute("data-held", "");
    await expect.poll(() => share(page)).toBeCloseTo(0.6, 2);
    await page.waitForTimeout(600);
    expect(await share(page)).toBeCloseTo(0.6, 2);
    await page.screenshot({ path: `${SHOTS}/word-pill-held.png` });
    // let go: it runs on from 0.6, not from the start
    await emit(page, "overlay-hold", {
      held: false,
      left_ms: 3000,
      total_ms: 5000,
    });
    await expect(bar).not.toHaveAttribute("data-held", "");
    await page.waitForTimeout(300);
    const after = await share(page);
    expect(after).toBeLessThan(0.6);
    expect(after).toBeGreaterThan(0.4);
  });

  test("the mouse on it tells the app", async ({ page }) => {
    await showPill(page);
    await page.getByTestId("word-pill").hover();
    await page.mouse.move(0, 0);
    const got = (await calls(page)).filter(([c]) => c === "word_pill_hover");
    expect(got).toEqual([
      ["word_pill_hover", { over: true }],
      ["word_pill_hover", { over: false }],
    ]);
  });
});

test("a notice on the dictation pill holds under the mouse too", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    path: "/src/overlay/index.html",
  });
  await page.setViewportSize({ width: 266, height: 50 });
  await emit(page, "overlay-notice", {
    code: "PasteFailed",
    source: "dictation",
    level: "error",
    detail: null,
  });
  await emit(page, "show-overlay", "notice");
  // the app's tracker gets the notice card as the area that holds
  await expect
    .poll(async () =>
      (await calls(page))
        .filter(([c]) => c === "overlay_pointer_regions")
        .some(([, a]) => a.hold && a.hold.w > 0),
    )
    .toBe(true);
  const card = page.locator("[data-hold]");
  await card.hover();
  await page.mouse.move(0, 49);
  const got = (await calls(page)).filter(([c]) => c === "word_pill_hover");
  expect(got).toEqual([
    ["word_pill_hover", { over: true }],
    ["word_pill_hover", { over: false }],
  ]);
});

test.describe("the call-ended row", () => {
  const openEnded = async (page: Page) => {
    await page.clock.install();
    await open(page, {
      lang: "en",
      theme: "dark",
      path: "/src/meeting-prompt/index.html?kind=ended&secs=4&app=Zoom",
    });
    await page.setViewportSize({ width: 488, height: 84 });
  };
  const hint = (page: Page) => page.locator(".reminder-title");

  test("stands still under the mouse and goes on from there", async ({
    page,
  }) => {
    await openEnded(page);
    await page.clock.runFor(1200);
    await expect(hint(page)).toHaveText("Ends in 3 s");
    await page.locator(".reminder-row").hover();
    await page.clock.runFor(30_000);
    await expect(hint(page)).toHaveText("Ends in 3 s");
    await page.screenshot({ path: `${SHOTS}/call-ended-held.png` });
    await page.mouse.move(0, 83);
    await page.clock.runFor(1500);
    await expect(hint(page)).toHaveText("Ends in 2 s");
  });

  test("gets at least a second after the mouse leaves", async ({ page }) => {
    await openEnded(page);
    await page.clock.runFor(3900);
    await page.locator(".reminder-row").hover();
    await page.clock.runFor(5000);
    await page.mouse.move(0, 83);
    await page.clock.runFor(300);
    // 0.1 s were left; it gets the full grace of 1 s
    await expect(hint(page)).toHaveText("Ends in 1 s");
    await page.clock.runFor(1000);
    await expect(hint(page)).toHaveText("Ends in 0 s");
  });
});

test("the meeting pill's no-speech note stays until the app ends it", async ({
  page,
}) => {
  await page.clock.install();
  await open(page, {
    lang: "de",
    theme: "dark",
    path: "/src/meeting-indicator/index.html",
  });
  await emit(page, "meeting-indicator-note", "noSpeech");
  const note = page.getByRole("status");
  await expect(note).toHaveText("Keine Sprache, nichts gespeichert.");
  // the app holds it while the mouse is on the pill (indicator.rs)
  await page.clock.runFor(20_000);
  await expect(note).toHaveText("Keine Sprache, nichts gespeichert.");
  await emit(page, "meeting-indicator-note", "");
  await expect(note).toBeHidden();
});

test.describe("the main window", () => {
  test("a toast stands still under the mouse", async ({ page }) => {
    await page.clock.install();
    await page.setViewportSize({ width: 1120, height: 720 });
    await open(page, { lang: "de", theme: "dark", section: "meetings" });
    await page.evaluate(async () => {
      const m = await import("/src/stores/noticeStore.ts");
      m.useNoticeStore.getState().notify({ title: "Kopieren fehlgeschlagen" });
    });
    const toast = page.locator("[data-notices]");
    await expect(toast).toContainText("Kopieren fehlgeschlagen");
    await page.clock.runFor(5000);
    await toast.hover();
    await page.clock.runFor(60_000);
    await expect(toast).toBeVisible();
    await page.screenshot({ path: `${SHOTS}/toast-held.png` });
    await page.mouse.move(10, 10);
    // 3 s were left: still there after 2.5 s, gone after 3 s
    await page.clock.runFor(2500);
    await expect(toast).toBeVisible();
    await page.clock.runFor(600);
    await expect(toast).toBeHidden();
  });

  test("the bar's no-speech text stands still under the mouse", async ({
    page,
  }) => {
    await page.clock.install();
    await page.setViewportSize({ width: 1120, height: 720 });
    await open(page, { lang: "de", theme: "dark", section: "meetings" });
    await expect(page.getByText("Nimmt nicht auf")).toBeVisible();
    await emit(page, "meeting-no-speech", "meeting-test");
    const text = page.getByText("Keine Sprache, nichts gespeichert.");
    await expect(text).toBeVisible();
    await page.clock.runFor(15_000);
    await page.getByTestId("record-bar-idle").hover();
    await page.clock.runFor(60_000);
    await expect(text).toBeVisible();
    await page.mouse.move(10, 10);
    // 5 s were left
    await page.clock.runFor(4500);
    await expect(text).toBeVisible();
    await page.clock.runFor(600);
    await expect(text).toBeHidden();
    await expect(page.getByText("Nimmt nicht auf")).toBeVisible();
  });
});
