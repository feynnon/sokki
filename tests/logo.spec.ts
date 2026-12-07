import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * One Sokki logo everywhere (Robin 2026-12-07, docs/design/logo.md): light
 * bars, the middle bar blue, on dark. Every surface that shows the logo on
 * dark is checked here by the colours the browser actually draws, so a
 * recoloured logo (the meeting banner drew blue bars with a white middle bar
 * until 0.2.124) fails. scripts/check-logo.sh checks the source.
 * Screenshots land in test-results/logo/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/logo";
const now = Date.now() / 1000;

/** Fills of every 7-bar logo on the page, middle bar at index 3. */
const logos = (page: Page) =>
  page.evaluate(() =>
    [...document.querySelectorAll("svg")]
      .map((svg) => {
        const bars = [...svg.querySelectorAll("rect")].filter((r) => {
          const w = r.getAttribute("width");
          return w === "5" || w === "12";
        });
        return bars.length === 7
          ? bars.map((r) => getComputedStyle(r).fill)
          : null;
      })
      .filter((x): x is string[] => x !== null),
  );

const rgb = (c: string) => c.match(/\d+/g)!.slice(0, 3).map(Number);

const expectMainLogo = async (page: Page) => {
  const all = await logos(page);
  expect(all.length).toBeGreaterThan(0);
  for (const fills of all) {
    expect(rgb(fills[3])).toEqual([138, 180, 255]); // #8ab4ff
    for (const [i, f] of fills.entries())
      if (i !== 3) for (const v of rgb(f)) expect(v).toBeGreaterThan(200);
  }
};

const surfaces: [string, string, ((p: Page) => Promise<void>) | null][] = [
  [
    "reminder",
    `/src/meeting-prompt/index.html?kind=reminder&key=&rows=${encodeURIComponent(
      JSON.stringify([
        {
          key: `${Math.round(now + 180)}|Weekly Review`,
          title: "Weekly Review",
          start: now + 180,
          end: now + 3780,
          service: "Meet",
        },
      ]),
    )}`,
    null,
  ],
  ["auto", "/src/meeting-prompt/index.html?kind=auto&app=", null],
  [
    "started",
    "/src/meeting-prompt/index.html?kind=started&screen=1&secs=45&key=option%2Bm&app=Zoom",
    null,
  ],
  [
    "no-speech",
    "/src/meeting-indicator/index.html",
    (p) =>
      p.evaluate(() =>
        (window as any).__emit("meeting-indicator-note", "noSpeech"),
      ),
  ],
];

for (const [name, path, then] of surfaces)
  test(`the main logo: ${name}`, async ({ page }) => {
    await open(page, { lang: "de", theme: "dark", path });
    await page.setViewportSize({ width: 488, height: 140 });
    if (then) await then(page);
    await page.waitForTimeout(300);
    await page.screenshot({ path: `${SHOTS}/${name}.png` });
    await expectMainLogo(page);
  });
