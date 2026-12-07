import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Abbreviations on the Wörterbuch page (dictionary.rs, Robin 29.11.2026:
 * "eig automatisch zu eigentlich"): add one as "kurz = lang", take a
 * suggestion, and turn a short word of the list into one. Made-up words.
 * Screenshots in test-results/abbreviations/ (or $SHOT_DIR).
 */
const SHOTS = process.env.SHOT_DIR ?? "test-results/abbreviations";

const openPage = (page: any, glossary?: string[]) =>
  open(page, { lang: "de", theme: "dark", section: "vocabulary", glossary });

test("an abbreviation is added as short = long", async ({ page }) => {
  await openPage(page, []);
  const section = page.getByRole("region", {
    name: "Abkürzungen, beim Tippen ausgeschrieben",
  });
  await expect(section).toBeVisible();
  const input = page.getByLabel("Abkürzung hinzufügen");
  await input.fill("bzgl = bezüglich");
  await input.press("Enter");
  const args = await page.evaluate(() => (window as any).__args);
  expect(args).toContainEqual([
    "dictionary_set_abbreviations",
    { list: [{ short: "bzgl", long: "bezüglich" }] },
  ]);
  await expect(section).toContainText("bzgl→bezüglich");
});

test("a suggestion is taken with one click", async ({ page }) => {
  await openPage(page, []);
  await page.getByRole("button", { name: /vllt.*vielleicht/ }).click();
  const args = await page.evaluate(() => (window as any).__args);
  expect(args).toContainEqual([
    "dictionary_set_abbreviations",
    { list: [{ short: "vllt", long: "vielleicht" }] },
  ]);
  await page.screenshot({ path: `${SHOTS}/1-page.png`, fullPage: true });
});

test("a short word in the list becomes an abbreviation", async ({ page }) => {
  await openPage(page, ["Brannwick", "eig", "Quorbit"]);
  // only short words of small letters get the arrow
  await expect(
    page.getByRole("button", { name: "Brannwick zur Abkürzung machen" }),
  ).toHaveCount(0);
  await page.getByRole("button", { name: "eig zur Abkürzung machen" }).click();
  const args = await page.evaluate(() => (window as any).__args);
  expect(args).toContainEqual([
    "dictionary_set_abbreviations",
    { list: [{ short: "eig", long: "eigentlich" }] },
  ]);
  await expect(
    page.getByRole("region", {
      name: "Abkürzungen, beim Tippen ausgeschrieben",
    }),
  ).toContainText("eig→eigentlich");
  await page.screenshot({ path: `${SHOTS}/2-eig-made.png`, fullPage: true });
});

test("a word from the pill's Bearbeiten waits in the field, selected", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "search" });
  await page.evaluate(() =>
    (window as any).__emit("vocabulary-edit", "omarchy"),
  );
  await expect(page.locator("#vocabulary-input")).toHaveValue("omarchy");
  await expect(page.locator("#vocabulary-input")).toBeFocused();
  const selected = await page.evaluate(() => {
    const el = document.getElementById("vocabulary-input") as HTMLInputElement;
    return el.value.slice(el.selectionStart ?? 0, el.selectionEnd ?? 0);
  });
  expect(selected).toBe("omarchy");
  await page.screenshot({
    path: `${SHOTS}/3-edit-word.png`,
    // Transitions done, so every run takes the same picture (scripts/ui-check.sh).
    animations: "disabled",
  });
  await page.locator("#vocabulary-input").fill("Omarchy");
  await page.locator("#vocabulary-input").press("Enter");
  const args = await page.evaluate(() => (window as any).__args);
  expect(JSON.stringify(args)).toContain("Omarchy");
});

test("both fields have an add button with its key", async ({ page }) => {
  await openPage(page, []);
  const buttons = page.getByRole("button", { name: "Hinzufügen" });
  await expect(buttons).toHaveCount(2);
  await expect(buttons.first()).toContainText("↩");
  await page.locator("#vocabulary-input").fill("Quorbit");
  await buttons.first().click();
  const args = await page.evaluate(() => (window as any).__args);
  expect(JSON.stringify(args)).toContain("Quorbit");
  await page.locator("#abbreviation-input").fill("bzgl = bezüglich");
  await buttons.nth(1).click();
  const after = await page.evaluate(() => (window as any).__args);
  expect(after).toContainEqual([
    "dictionary_set_abbreviations",
    { list: [{ short: "bzgl", long: "bezüglich" }] },
  ]);
  await page.locator("#vocabulary-input").fill("omarchy");
  await page.screenshot({ path: `${SHOTS}/4-add-buttons.png` });
});
