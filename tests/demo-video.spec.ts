import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Frames for the demo video (docs/demo-video.md, video/): the sample-style
 * meeting in English, its summary, a cite's quote, the jump into the
 * transcript. Fake app, invented people (Anna, Ben, you).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/demo-video";

const transcript = [
  "[00:00] Anna: Can we still make Friday for the spring campaign?",
  "[00:06] Ben: I'd rather move the launch to Monday. The copy isn't final yet.",
  "[00:11] You: Monday works. I'll set up the ads.",
  "[02:40] Anna: Budget stays at 4,000 euros, 1,500 of that for ads.",
  "[05:18] Ben: I'll send the final copy by Friday noon.",
  "[06:02] You: Then I'll do two ad variants over the weekend.",
].join("\n");

const summary =
  "## Summary\n\n- The spring campaign launches on Monday instead of Friday.\n- Budget stays at €4,000, €1,500 of it for ads.\n\n## Decisions\n\n- Launch moves to Monday.\n\n## Tasks\n\n- [ ] **Ben**: final copy by Friday noon\n- [ ] **You**: two ad variants";

const cites = [
  { line: 2, lines: [1], start_s: [6] },
  { line: 3, lines: [3], start_s: [160] },
  { line: 11, lines: [4], start_s: [318] },
  { line: 12, lines: [5], start_s: [362] },
];

const record = {
  id: "d1",
  started_at: new Date().toISOString(),
  duration_s: 24 * 60,
  status: { kind: "done" },
  tracks: ["mic.flac", "system.flac"],
  source_app: "Zoom",
  title: "Launch plan for the spring campaign",
  note_path: "/tmp/sokki-notes/d1.md",
  speakers: ["Anna", "Ben", "You"],
  warnings: [],
  summary_missing: null,
  audio_deleted: false,
  online: true,
};

async function note(page: Page) {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    extra: {
      list_meetings: [record],
      get_meeting_note: { summary, transcript, combined: "", cites },
    },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole("tab", { name: "AI summary" }).click();
  const point = page.locator("[data-cited]").filter({ hasText: "Budget" });
  await expect(point).toBeVisible();
  await page.waitForTimeout(400);
  return point;
}

test.use({ deviceScaleFactor: 2 });

test("demo: summary, quote, jump", async ({ page }) => {
  const point = await note(page);
  await page.mouse.move(5, 795);
  await page.screenshot({ path: `${SHOTS}/1-summary.png` });
  await point.hover();
  await expect(page.locator("[data-quote]")).toBeVisible();
  // English quote marks in English (it showed „…“ before 30.11.).
  await expect(page.locator("[data-quote]")).toContainText(
    "“Budget stays at 4,000 euros, 1,500 of that for ads.”",
  );
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/2-quote.png` });
  await point.click();
  await expect(page.locator("[data-focused]")).toContainText("4,000 euros");
  await page.mouse.move(5, 795);
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${SHOTS}/3-jump.png` });
});

test("demo: vocabulary learned from typing and speaking", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "vocabulary",
    // Made-up words, as Sokki would learn them from typing and dictation.
    learned: ["Quorbit", "Feldmoos", "Tarnlicht", "Wimbelkraut"],
    heardAs: [
      { heard: "Kwor bit", word: "Quorbit" },
      { heard: "Feld Moos", word: "Feldmoos" },
      { heard: "Wimmel Kraut", word: "Wimbelkraut" },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(page.getByText("Kwor bit")).toBeVisible();
  await page.getByText("Kwor bit").scrollIntoViewIfNeeded();
  await page.mouse.move(5, 795);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/4-vocabulary.png` });
});

test("demo: your data", async ({ page }) => {
  await open(page, { lang: "en", theme: "dark" });
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(page.getByText(/hours/i).first()).toBeVisible();
  await page.mouse.move(5, 795);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/5-your-data.png` });
});

test("demo: the word pill offers a new typed word", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    path: "/src/overlay/index.html",
  });
  await page.setViewportSize({ width: 640, height: 50 });
  await page.evaluate(() => {
    (window as any).__emit("overlay-word", { kind: "offer", word: "Quorbit" });
    (window as any).__emit("show-overlay", "word");
  });
  await expect(page.getByTestId("word-pill")).toContainText(
    "Add Quorbit to Vocabulary?",
  );
  await page.waitForTimeout(300);
  await page.screenshot({
    path: `${SHOTS}/6-word-pill.png`,
    omitBackground: true,
  });
});
