import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The "call ended" window (meeting/prompt.rs, Kind::Ended): Sokki stops in
 * 4 s, counting down with a draining bar, and one click keeps it running
 * (Robin, 2026-11-30). Headless, with the fake app from fake-app.ts.
 * Screenshots land in test-results/call-ended/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/call-ended";

const openEnded = async (page: Page, lang: "de" | "en") => {
  await open(page, {
    lang,
    theme: "dark",
    path: "/src/meeting-prompt/index.html?kind=ended&secs=4&app=Google%20Meet",
  });
  // The window Rust opens (WIDTH x 160).
  await page.setViewportSize({ width: 360, height: 160 });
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
    const hint = page.locator(".hint");
    await expect(hint).toHaveText(
      lang === "de" ? "Sokki stoppt in 4 s" : "Sokki stops in 4 s",
    );
    await page.screenshot({ path: `${SHOTS}/${lang}-4s.png` });
    await expect(hint).toHaveText(/ 2 s$/, { timeout: 3000 });
    await page.screenshot({ path: `${SHOTS}/${lang}-2s.png` });
    // The bar drains: narrower now than the track.
    const [bar, track] = await Promise.all([
      page.locator(".countdown-bar").boundingBox(),
      page.locator(".countdown").boundingBox(),
    ]);
    expect(bar!.width).toBeLessThan(track!.width * 0.75);
    // Everything fits the window: no scrolling, buttons inside.
    const fits = await page.evaluate(
      () => document.documentElement.scrollHeight <= window.innerHeight,
    );
    expect(fits).toBe(true);
    await expect(hint).toHaveText(/ 0 s$/, { timeout: 3000 });
  });
}

test("one click keeps it running", async ({ page }) => {
  await openEnded(page, "de");
  await page.getByRole("button", { name: "Weiter aufnehmen" }).click();
  expect(await answers(page)).toEqual(["keep"]);
});
