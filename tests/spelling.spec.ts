import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The Wörterbuch page's spelling card (src-tauri/src/dictionary.rs): how Sokki
 * writes English, and the typos the user keeps typing. Headless, with a fake
 * app; the typos are made up.
 */
const SHOTS = process.env.SHOT_DIR ?? "test-results/spelling";

const typos = () => [
  { typed: "definately", fix: "definitely", count: 4, fixed: true },
  { typed: "recieve", fix: "receive", count: 3, fixed: false },
  { typed: "wierd", fix: "weird", count: 2, fixed: false },
];

async function calls(page: import("@playwright/test").Page) {
  return page.evaluate(() => (window as any).__args as [string, any][]);
}

test("English spelling: American first, changed with one click", async ({
  page,
}) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "vocabulary",
    english: "british",
    typos: typos(),
  });
  const group = page.getByRole("radiogroup", { name: "English spelling" });
  const radios = group.getByRole("radio");
  await expect(radios).toHaveText(["American", "British", "Both"]);
  await expect(group.getByRole("radio", { name: "British" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await group.getByRole("radio", { name: "American" }).click();
  expect(await calls(page)).toContainEqual([
    "change_english_spelling_setting",
    { value: "american" },
  ]);
  await expect(group.getByRole("radio", { name: "American" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
});

test("typos you repeat: fixed ones and ones to fix from now on", async ({
  page,
}) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "vocabulary",
    english: "american",
    typos: typos(),
  });
  const card = page.getByRole("region", { name: "Spelling" });
  await expect(card).toContainText("Typos you repeat");
  await expect(card).toContainText("definately → definitely · 4×");
  await expect(card).toContainText("Fixed automatically");
  await card.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SHOTS}/spelling-card.png`, fullPage: true });
  await card.getByRole("button", { name: "Fix from now on" }).first().click();
  await card.getByRole("button", { name: "Stop fixing definately" }).click();
  const got = await calls(page);
  expect(got).toContainEqual([
    "dictionary_add_typo_fix",
    { typed: "recieve", fix: "receive" },
  ]);
  expect(got).toContainEqual([
    "dictionary_remove_typo_fix",
    { typed: "definately" },
  ]);
});

test("no typos yet: says when they show up", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "vocabulary" });
  const card = page.getByRole("region", { name: "Rechtschreibung" });
  await expect(card).toContainText("Noch keine.");
  await expect(card.getByRole("radio", { name: "Beides" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
});
