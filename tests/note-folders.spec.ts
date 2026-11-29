import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Where notes live, design C · Ordner (Robin, 2026-11-29): "Notizen" in the
 * sidebar with Alle | Meetings | Nur Notizen under it, like mailboxes in
 * Mail. "+ Notiz" opens an empty note at once; "Aufnahme starten" in a
 * note makes a meeting of it. Fake app, invented notes.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/note-folders";

test("folders: Alle shows both, Meetings no notes, Nur Notizen only notes", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    notes: true,
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  const nav = page.getByRole("navigation");
  await expect(nav.getByRole("button", { name: "Notizen", exact: true })).toBeVisible();
  for (const f of ["Alle", "Meetings", "Nur Notizen"])
    await expect(
      nav.getByRole("button", { name: f, exact: true }),
    ).toBeVisible();
  const list = page.locator("[data-kind]");
  await expect(page.getByRole("heading", { name: "Alle" })).toBeVisible();
  await expect(list.filter({ hasText: "Ideen Herbstaktion" })).toHaveAttribute(
    "data-kind",
    "note",
  );
  await expect(list.filter({ hasText: "Wochenplanung Produkt" })).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/alle-de.png` });

  await nav.getByRole("button", { name: "Meetings", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Meetings" })).toBeVisible();
  await expect(page.locator('[data-kind="note"]')).toHaveCount(0);
  await expect(list.filter({ hasText: "Wochenplanung Produkt" })).toBeVisible();

  await nav.getByRole("button", { name: "Nur Notizen" }).click();
  await expect(page.locator('[data-kind="meeting"]')).toHaveCount(0);
  await expect(page.locator('[data-kind="note"]')).toHaveCount(1);
  // The note opens with its text and "Aufnahme starten".
  await page.locator('[data-kind="note"]').click();
  await expect(
    page.locator("[data-note-toolbar]").getByRole("button", {
      name: "Aufnahme starten",
    }),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/nur-notizen-de.png` });
});

test("+ Notiz: an empty note at once, its first line becomes the title", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    notes: true,
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole("button", { name: "Neue Notiz" }).click();
  const editor = page.getByRole("textbox", { name: "Deine Notizen" });
  await expect(editor).toBeFocused();
  await expect(
    page.locator('[data-kind="note"]').filter({ hasText: "Neue Notiz" }),
  ).toBeVisible();
  await editor.pressSequentially("Fragen an die Druckerei");
  await editor.press("Enter");
  await editor.pressSequentially("Papier 170 g?");
  await expect(
    page
      .locator('[data-kind="note"]')
      .filter({ hasText: "Fragen an die Druckerei" }),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/neue-notiz-de.png` });
});

test("Aufnahme starten: the note becomes a meeting with its lines", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    notes: true,
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "Nur Notizen" })
    .click();
  await page.locator('[data-kind="note"]').click();
  const editor = page.getByRole("textbox", { name: "Deine Notizen" });
  await editor.fill("Gutschein für Stammkunden");
  await editor.blur();
  await page.getByRole("button", { name: "Aufnahme starten" }).click();
  // Now recording: notes left, live text right, the lines kept.
  await expect(page.locator("[data-live-column]")).toBeVisible();
  await expect(
    page.getByRole("textbox", { name: "Deine Notizen" }),
  ).toHaveValue("Gutschein für Stammkunden");
  await expect(page.locator('[data-kind="note"]')).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Alle" })).toBeVisible();
});

test("English: Notes with All | Meetings | Notes only", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "light",
    section: "meetings",
    notes: true,
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  const nav = page.getByRole("navigation");
  for (const f of ["Notes", "All", "Meetings", "Notes only"])
    await expect(
      nav.getByRole("button", { name: f, exact: true }),
    ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/all-en.png` });
});
