import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * What the word judge learned while the user typed (src-tauri word_judge.rs), on the
 * Wörterbuch page: each rule with Undo. Headless, with a fake app; the words are made up.
 */
const SHOTS = process.env.SHOT_DIR ?? "test-results/word-judge";

const now = Date.now();
const judged = () => [
  {
    t: now - 2 * 60000,
    word: "definately",
    verdict: "misspelling" as const,
    correct: "definitely",
    action: { kind: "fix" as const, fix: "definitely" },
    from: "mac",
  },
  {
    t: now - 2 * 60000,
    word: "Quorbit",
    verdict: "new_word" as const,
    correct: "Quorbit",
    action: { kind: "add" as const, word: "Quorbit" },
    from: "mac",
  },
  {
    t: now - 26 * 3600000,
    word: "Abstimmugn",
    verdict: "typo" as const,
    correct: "Abstimmung",
    action: { kind: "fix" as const, fix: "Abstimmung" },
    from: "phone",
  },
];

test("the Wörterbuch lists what Sokki learned, and Undo takes one back", async ({
  page,
}) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "vocabulary",
    judged: judged(),
  });
  const card = page.getByRole("region", { name: "Learned while you typed" });
  const rows = card.getByTestId("judged-row");
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(0)).toContainText("definately→definitelyTypo");
  await expect(rows.nth(1)).toContainText("QuorbitNew word");
  await expect(rows.nth(2)).toContainText("phone");
  await page.screenshot({ path: `${SHOTS}/learned.png`, fullPage: true });
  await rows.nth(1).getByRole("button", { name: "Undo" }).click();
  await expect(rows).toHaveCount(2);
  const args = await page.evaluate(
    () => (window as any).__args as [string, any][],
  );
  expect(args).toContainEqual(["word_judge_undo", { word: "Quorbit" }]);
});

test("nothing learned yet: no card", async ({ page }) => {
  await open(page, { lang: "de", theme: "light", section: "vocabulary" });
  await expect(
    page.getByText("Abkürzungen", { exact: false }).first(),
  ).toBeVisible();
  await expect(
    page.getByRole("region", { name: "Beim Tippen gelernt" }),
  ).toHaveCount(0);
});

test("the list in German, for the canvas", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "vocabulary",
    judged: judged(),
  });
  const card = page.getByRole("region", { name: "Beim Tippen gelernt" });
  await expect(card.getByTestId("judged-row")).toHaveCount(3);
  await page.screenshot({ path: `${SHOTS}/learned-de.png` });
});
