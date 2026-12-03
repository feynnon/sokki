import { test, type Page } from "@playwright/test";
import { writeFileSync } from "node:fs";
import { open, type Scenario } from "./fake-app";

// The frames of the canvas board "Coach-Weg-A-Animation" (Robin 2026-12-03:
// "Das Leuchten kann sogar noch mit ner leichten Animation kombiniert
// werden … Kannste das in Claude design darstellen?"): the profile with its
// gear, the whole Einstellungen page as one tall picture, where the Coach
// card sits and how far the page scrolls. The board plays them as a loop
// (click, open, scroll, glow). Design pictures, not a regression test.
// Runs only with DESIGN=1: DESIGN=1 SHOT_DIR=… bunx playwright test tests/coach-settings-animation.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/coach-weg-animation";
test.skip(!process.env.DESIGN, "design pictures only with DESIGN=1");

const de: Scenario = {
  lang: "de",
  theme: "dark",
  section: "coach",
  summaryModel: "claude_cli|sonnet",
  coachPrompt: {
    text: "Du bekommst die Transkripte … (von Claude angepasst)",
    by: "Claude",
    at_ms: new Date(2026, 11, 3, 9, 14).getTime(),
  },
};

const scroller = (page: Page) =>
  page.evaluateHandle(() => {
    let e: HTMLElement | null = document.getElementById("sokki-settings-coach");
    while (e && !(getComputedStyle(e).overflowY === "auto"))
      e = e.parentElement;
    return e!;
  });

test("frames", async ({ page }) => {
  await open(page, de);
  const gear = page.locator("[data-coach-profile-settings]");
  const g = (await gear.boundingBox())!;
  await page.screenshot({ path: `${OUT}/profile.png` });
  await gear.click();
  await page.waitForTimeout(3200); // the scroll and the glow are over
  await page.screenshot({ path: `${OUT}/arrived.png` });
  const sc = await scroller(page);
  const target = await sc.evaluate((e: HTMLElement) => e.scrollTop);
  const box = await sc.evaluate((e: HTMLElement) => {
    const r = e.getBoundingClientRect();
    return {
      x: r.left,
      y: r.top,
      w: r.width,
      h: e.clientHeight,
      full: e.scrollHeight,
    };
  });
  const card = await page.evaluate(() => {
    const r = document
      .querySelector("#sokki-settings-coach .vb-card")!
      .getBoundingClientRect();
    return { x: r.left, y: r.top, w: r.width, h: r.height };
  });
  // The whole page from the top, as one picture (the bar is drawn on top
  // of it by the board).
  await sc.evaluate((e: HTMLElement) => (e.scrollTop = 0));
  await page.setViewportSize({ width: 1120, height: box.full + box.y + 52 });
  await page.waitForTimeout(300);
  await page.screenshot({
    path: `${OUT}/settings-tall.png`,
    clip: { x: box.x, y: box.y, width: box.w, height: box.full },
  });
  writeFileSync(
    `${OUT}/frames.json`,
    JSON.stringify(
      {
        gear: { x: g.x + g.width / 2, y: g.y + g.height / 2 },
        content: { x: box.x, y: box.y, w: box.w, h: box.h },
        target,
        // The card in the tall picture.
        card: {
          x: card.x - box.x,
          y: card.y - box.y + target,
          w: card.w,
          h: card.h,
        },
      },
      null,
      1,
    ),
  );
});
