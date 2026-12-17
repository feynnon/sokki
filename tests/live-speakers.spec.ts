import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Speakers in the live text (design A, 17.12.2026): each line names its
 * speaker as the finished transcript does ("Du:", "Speaker 2:"); a name
 * Sortformer's stream guessed is dotted until a speaker window confirms
 * it, and a name a window changed is highlighted for a moment. Fake app,
 * invented meeting.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/live-speakers";

const me = (sure: boolean) => ({ id: "mic:S1", me: true, number: null, sure });
const other = (n: number, sure: boolean) => ({
  id: `system:S${n - 1}`,
  me: false,
  number: n,
  sure,
});

const guessed = [
  {
    start_s: 722,
    text: "Dann gehen wir die Druckdateien kurz durch.",
    speaker: me(true),
  },
  {
    start_s: 729,
    text: "Die Druckerei braucht sie bis Freitag.",
    speaker: other(2, true),
  },
  {
    start_s: 741,
    text: "Ich kann die Anzeigen bis Donnerstag fertig machen.",
    speaker: other(3, true),
  },
  {
    start_s: 758,
    text: "Und was ist mit dem Budget für den Herbst?",
    speaker: other(2, false),
  },
  // Not heard by any window or the stream yet.
  { start_s: 766, text: "Das klären wir morgen.", speaker: null },
];

test("live lines name their speaker; a guess is dotted, a change flashes", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    recording: true,
    extra: {},
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.evaluate((lines) => {
    (window as unknown as { __override: unknown }).__override = { meeting_live_transcript: lines };
  }, guessed);
  const column = page.locator("[data-live-column]");
  await expect(column).toContainText("Du: Dann gehen wir");
  await expect(column).toContainText("Speaker 2: Die Druckerei");
  await expect(column).toContainText("Speaker 3: Ich kann");
  // No speaker yet: the line as today, without a name.
  await expect(column.getByText("Das klären wir morgen.")).toBeVisible();
  const guess = column.locator('[data-live-speaker="guess"]');
  await expect(guess).toHaveCount(1);
  await expect(guess).toHaveText("Speaker 2:");
  await expect(guess).toHaveAttribute("title", /Nach der Stimme geraten/);
  await expect(guess).toHaveClass(/decoration-dotted/);
  await page.screenshot({ path: `${SHOTS}/guessed-de.png` });

  // The next window: the guessed line was Speaker 3, now sure.
  const corrected = guessed.map((l) =>
    l.start_s === 758 ? { ...l, speaker: other(3, true) } : l,
  );
  await page.evaluate((lines) => {
    (window as unknown as { __override: unknown }).__override = { meeting_live_transcript: lines };
  }, corrected);
  await expect(column).toContainText("Speaker 3: Und was ist mit dem Budget");
  await expect(column.locator('[data-live-speaker="guess"]')).toHaveCount(0);
  const flashed = column
    .locator('[data-live-speaker="sure"]')
    .filter({ hasText: "Speaker 3:" })
    .last();
  await expect(flashed).toHaveClass(/bg-\[color-mix/);
  await page.screenshot({ path: `${SHOTS}/corrected-de.png` });
  // The highlight goes after a moment.
  await expect(flashed).not.toHaveClass(/bg-\[color-mix/, { timeout: 6000 });
});
