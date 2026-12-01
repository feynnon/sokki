import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Right-click a row in the meetings list: "Delete" (Robin, 2026-12-01).
 * It deletes at once, as the "…" menu does; the row below opens if the
 * deleted one was open. A meeting that records or is processed can't go
 * yet. Fake app, invented meetings.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/row-menu";

const row = (page: Page, id: string) =>
  page.locator(`[data-meeting-row="${id}"]`);
const calls = (page: Page) =>
  page.evaluate(() => (window as any).__calls as string[]);

test("right-click deletes the open meeting; the row below opens", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    notes: true,
  });
  await row(page, "m1").click();
  await expect(row(page, "m1")).toHaveAttribute("aria-current", "true");

  await row(page, "m1").click({ button: "right" });
  const menu = page.getByRole("menu");
  const del = menu.getByRole("menuitem", { name: "Delete meeting and audio" });
  await expect(del).toBeEnabled();
  await expect(del).toBeFocused();
  await page.screenshot({ path: `${SHOTS}/menu-en.png` });

  await del.click();
  await expect(menu).toBeHidden();
  await expect(row(page, "m1")).toHaveCount(0);
  // m2 was below m1 (yesterday); it opens in the reader.
  await expect(row(page, "m2")).toHaveAttribute("aria-current", "true");
  await expect(page.locator('[data-meeting-page="m2"]')).toBeVisible();
  expect(await calls(page)).toContain("delete_meeting");
  // The list stays without it after the reload.
  await page.waitForTimeout(300);
  await expect(row(page, "m1")).toHaveCount(0);
  await page.screenshot({ path: `${SHOTS}/after-en.png` });
});

test("a note gets the same menu; deleting another row keeps the open one", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    notes: true,
  });
  await row(page, "m2").click();
  // The board on the canvas: the menu on a meeting, in German.
  await row(page, "m1").click({ button: "right" });
  await expect(
    page.getByRole("menuitem", { name: "Meeting und Audio löschen" }),
  ).toBeFocused();
  await page.screenshot({ path: `${SHOTS}/menu-de.png` });
  await page.keyboard.press("Escape");
  await row(page, "n1").click({ button: "right" });
  await page
    .getByRole("menu")
    .getByRole("menuitem", { name: "Notiz löschen" })
    .click();
  await expect(row(page, "n1")).toHaveCount(0);
  await expect(row(page, "m2")).toHaveAttribute("aria-current", "true");
});

test("Escape and a click elsewhere close the menu without deleting", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, { lang: "en", theme: "dark", section: "meetings" });
  await row(page, "m2").click({ button: "right" });
  await expect(page.getByRole("menu")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toBeHidden();
  await row(page, "m2").click({ button: "right" });
  await page.mouse.click(900, 400);
  await expect(page.getByRole("menu")).toBeHidden();
  await expect(row(page, "m2")).toHaveCount(1);
  expect(await calls(page)).not.toContain("delete_meeting");
});

test("a recording or processing meeting can't be deleted; the item says why", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    recording: true,
    m1: {
      status: { kind: "processing", stage: "transcribing", progress: 0.4 },
    },
  });
  await row(page, "rec").click({ button: "right" });
  let del = page.getByRole("menu").getByRole("menuitem");
  await expect(del).toBeDisabled();
  await expect(del).toContainText("Stop the recording first");
  await page.keyboard.press("Escape");

  await row(page, "m1").click({ button: "right" });
  del = page.getByRole("menu").getByRole("menuitem");
  await expect(del).toBeDisabled();
  await expect(del).toContainText("Possible once processing is done");
  await page.screenshot({ path: `${SHOTS}/processing-en.png` });
  await del.click({ force: true });
  await expect(row(page, "m1")).toHaveCount(1);
  expect(await calls(page)).not.toContain("delete_meeting");
});
