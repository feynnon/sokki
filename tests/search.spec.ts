import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Search (card ask-meetings, design C): its own page, ⌘K from anywhere,
 * passages with where and when, filters, and the thread of one topic.
 * Fake app, invented meetings and dictations (`searchCorpus`).
 */

async function typeQuery(page: Page, q: string) {
  const field = page.locator("[data-search-field]");
  await field.fill("");
  await field.pressSequentially(q);
}

test("⌘K opens Search from anywhere, with the field focused", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  const nav = page.getByRole("button", { name: /Suchen/ });
  await expect(nav).toContainText("⌘K");
  await page.locator("body").click();
  await page.keyboard.press("Meta+k");
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "search",
  );
  await expect(page.locator("[data-search-field]")).toBeFocused();
});

test("passages sit under their meeting, minute left, and open there", async ({
  page,
}) => {
  // Robin, 2.12.2026: calm, text only, nothing to listen to (design B,
  // filters hidden).
  await open(page, { lang: "de", theme: "dark", section: "search" });
  await expect(page.locator("[data-search-filters]")).toBeVisible();
  await expect(page.getByRole("radio", { name: "Diktate" })).toHaveCount(0);
  await typeQuery(page, "Export");
  await expect(page.locator("[data-search-count]")).toHaveText("5 Stellen");
  const groups = page.locator("[data-search-group]");
  await expect(groups).toHaveCount(4);
  // Newest first: the meeting from today, Jonas at 00:06.
  await expect(groups.first()).toContainText("Wochenplanung Produkt");
  const first = page.locator('[data-hit="0"]');
  await expect(first).toContainText("00:06");
  await expect(first).toContainText("Jonas: Ich würde den Export");
  await expect(first.locator("mark")).toHaveText("Export");
  // One meeting's two passages under one heading.
  await expect(groups.nth(2).locator("[data-hit]")).toHaveCount(2);
  await expect(page.locator("[data-search-page] [data-play-from]")).toHaveCount(
    0,
  );
  await page.screenshot({ path: "test-results/search/suchen-de.png" });
  // ↩ opens the transcript at that turn.
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "meetings",
  );
  await expect(page.locator("[data-play-from]")).toHaveAttribute(
    "data-play-from",
    "00:06",
  );
});

test("↓ moves through the results in the order they're drawn", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "search" });
  await typeQuery(page, "Export");
  await page.keyboard.press("ArrowDown");
  await expect(page.locator('[data-hit="1"]')).toHaveClass(/bg-wash/);
  await expect(page.locator("[data-search-group]").nth(1)).toContainText(
    "Eigene Notizen",
  );
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  const third = page.locator("[data-search-group]").nth(2);
  await expect(third.locator('[data-hit="3"]')).toHaveClass(/bg-wash/);
});

test("filters: kind, and a hint when a person hides everything", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "search" });
  await typeQuery(page, "Freitag");
  await expect(page.locator("[data-search-count]")).toHaveText("2 Stellen");
  await page.locator("[data-search-filters]").click();
  await page.getByRole("radio", { name: "Diktate" }).click();
  await expect(page.locator("[data-search-count]")).toHaveText("Eine Stelle");
  await expect(page.locator("[data-search-group]")).toContainText("Diktat");
  await page.getByRole("radio", { name: "Alles" }).click();
  // Lea never said "Freitag": the page offers to drop the person.
  await page.getByRole("button", { name: "Alle Personen" }).click();
  await page.getByRole("button", { name: "Lea", exact: true }).click();
  const empty = page.locator("[data-search-empty]");
  await expect(empty).toContainText("Nichts gefunden.");
  await empty.getByRole("button", { name: "Alle Personen: 2" }).click();
  await expect(page.locator("[data-search-count]")).toHaveText("2 Stellen");
});

test("a dictation opens in Dictations, marked", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "search" });
  await typeQuery(page, "Folien");
  await expect(page.locator("[data-search-group]")).toContainText(
    "Diktat in Mail",
  );
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "history",
  );
  await expect(page.locator('[data-dictation="3"]')).toHaveClass(
    /bg-logo-primary/,
  );
});

test("Verlauf: one topic across meetings, oldest first, to the decision", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "search" });
  await typeQuery(page, "Export");
  await page.getByRole("radio", { name: "Verlauf" }).click();
  const steps = page.locator("[data-role]");
  await expect(steps).toHaveCount(4);
  await expect(page.locator("[data-search-count]")).toContainText("3 Meetings");
  await expect(steps.first()).toHaveAttribute("data-role", "first");
  await expect(steps.first()).toContainText("Erste Erwähnung");
  await expect(steps.first()).toContainText("1:1 mit Jonas");
  const decided = page.locator('[data-role="decision"]');
  await expect(decided).toContainText("Entschieden");
  await expect(decided).toContainText("Export kommt mit 1.5.");
  await expect(decided).toContainText("Ich würde den Export lieber");
});

test("results show within 100 ms of a keystroke (fake index)", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "search" });
  const times: number[] = [];
  for (const q of ["Ex", "Exp", "Expo", "Expor", "Export"]) {
    await page.locator("[data-search-field]").fill(q);
    await expect(page.locator("[data-search-count]")).toBeVisible();
    await page.waitForTimeout(150);
    times.push(
      Number(
        await page.locator("[data-search-page]").getAttribute("data-search-ms"),
      ),
    );
  }
  console.log(`keystroke → results on screen: ${times.join(", ")} ms`);
  expect(Math.max(...times)).toBeLessThan(100);
});
