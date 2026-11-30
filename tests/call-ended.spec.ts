import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The "call ended" card (meeting/prompt.rs, Kind::Ended; canvas Call-Ende-1,
 * Robin's pick 2026-11-30): one row like the reminder, "Sokki stops in 4 s"
 * counting down over a draining bar; "Keep recording" keeps it, "Stop" stops
 * at once. Headless, with the fake app from fake-app.ts. Screenshots land in
 * test-results/call-ended/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/call-ended";

/** The clear window Rust opens for it (ENDED_WIDTH × 84). */
const WINDOW = { width: 448, height: 84 };

const openEnded = async (page: Page, lang: "de" | "en") => {
  await open(page, {
    lang,
    theme: "dark",
    path: "/src/meeting-prompt/index.html?kind=ended&secs=4&app=Zoom",
  });
  await page.setViewportSize(WINDOW);
};

const answers = (page: Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][])
      .filter(([c]) => c === "meeting_prompt_answer")
      .map(([, a]) => a.answer),
  );

for (const lang of ["de", "en"] as const) {
  test(`call ended counts down to the stop (${lang})`, async ({ page }) => {
    await openEnded(page, lang);
    await expect(page.locator(".reminder-time")).toHaveText(
      lang === "de" ? "Call beendet" : "Call ended",
    );
    const hint = page.locator(".reminder-title");
    await expect(hint).toHaveText(
      lang === "de" ? "Sokki stoppt in 4 s" : "Sokki stops in 4 s",
    );
    await page.screenshot({ path: `${SHOTS}/${lang}-4s.png` });
    await expect(hint).toHaveText(/ 2 s$/, { timeout: 3000 });
    await page.screenshot({ path: `${SHOTS}/${lang}-2s.png` });
    // The bar drains: narrower now than its track.
    const [bar, track] = await Promise.all([
      page.locator(".countdown-bar").boundingBox(),
      page.locator(".countdown").boundingBox(),
    ]);
    expect(bar!.width).toBeLessThan(track!.width * 0.75);
    // Nothing cut off: the card and both buttons fit the window, the title
    // is not shortened.
    const fit = await page.evaluate(() => {
      const row = document
        .querySelector(".reminder-row")!
        .getBoundingClientRect();
      const title = document.querySelector<HTMLElement>(".reminder-time")!;
      return {
        w: document.documentElement.scrollWidth,
        h: document.documentElement.scrollHeight,
        right: row.right,
        clipped: title.scrollWidth > title.clientWidth,
      };
    });
    expect(fit.w).toBeLessThanOrEqual(WINDOW.width);
    expect(fit.h).toBeLessThanOrEqual(WINDOW.height);
    expect(fit.right).toBeLessThanOrEqual(WINDOW.width);
    expect(fit.clipped).toBe(false);
    await expect(hint).toHaveText(/ 0 s$/, { timeout: 3000 });
  });
}

test("one click keeps it running, and the row says so", async ({ page }) => {
  await openEnded(page, "de");
  await page.getByRole("button", { name: "Weiter aufnehmen" }).click();
  expect(await answers(page)).toEqual(["keep"]);
  await expect(page.locator(".reminder-time")).toHaveText(
    "Aufnahme läuft weiter",
  );
  await expect(page.getByRole("button")).toHaveCount(0);
  await page.screenshot({ path: `${SHOTS}/de-kept.png` });
});

test("Stop stops at once", async ({ page }) => {
  await openEnded(page, "en");
  await page.getByRole("button", { name: "Stop" }).click();
  expect(await answers(page)).toEqual(["stop"]);
});
