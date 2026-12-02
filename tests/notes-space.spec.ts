import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The notes space (Notizraum A, Eingang A, Robin 2026-12-02): a sidebar row
 * "Notizen ⇧⌘N" turns the window into a folder tree and a note. Fake app,
 * an invented folder (`FAKE_VAULT`); nothing touches a real vault.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/notes-space";

const nav = (page: Page) => page.getByRole("navigation", { name: "Sections" });
const space = (page: Page) => page.getByTestId("notes-space");
const tree = (page: Page) => page.getByRole("tree");
const row = (page: Page, path: string) =>
  page.locator(`[role=treeitem][data-path="${path}"]`);
const editor = (page: Page) => page.locator(".notes-editor .cm-content");

async function openPlanung(page: Page) {
  if (await page.getByTestId("notes-space-door").isVisible())
    await page.getByTestId("notes-space-door").click();
  await row(page, "Projekte").click();
  await row(page, "Projekte/Gartenhaus").click();
  await row(page, "Projekte/Gartenhaus/Planung.md").click();
  await expect(editor(page)).toContainText("Fundament muss vor dem Frost");
}

test("sidebar: Meetings, then Notizen ⇧⌘N; no folders under it", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await page.setViewportSize({ width: 1120, height: 720 });
  const n = nav(page);
  await expect(
    n.getByRole("button", { name: "Meetings", exact: true }),
  ).toBeVisible();
  const door = page.getByTestId("notes-space-door");
  await expect(door).toHaveText(/Notizen\s*⇧⌘N/);
  for (const gone of ["Alle", "Nur Notizen"])
    await expect(
      n.getByRole("button", { name: gone, exact: true }),
    ).toHaveCount(0);
  // The meeting list: "Meetings", no "+ Notiz" any more.
  await expect(page.getByRole("heading", { name: "Meetings" })).toBeVisible();
  await expect(page.getByRole("button", { name: /Notiz$/ })).toHaveCount(0);
  await door.hover();
  await page.screenshot({ path: `${SHOTS}/eingang-de.png` });
});

test("in and out at once: click, Esc, ‹ Sokki, ⇧⌘N", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    recording: true,
  });
  // Click to visible, measured in the page.
  const ms = await page.evaluate(async () => {
    const t0 = performance.now();
    (
      document.querySelector('[data-testid="notes-space-door"]') as HTMLElement
    ).click();
    for (let i = 0; i < 100; i++) {
      if (document.querySelector('[data-testid="notes-space"]')) break;
      await new Promise((r) => requestAnimationFrame(r));
    }
    return performance.now() - t0;
  });
  console.log(`notes space visible after ${ms.toFixed(1)} ms`);
  expect(ms).toBeLessThan(100);
  await expect(space(page)).toBeVisible();
  // Sidebar, list and recording bar are gone; nothing about the recording.
  await expect(nav(page)).toBeHidden();
  await expect(page.getByText("Wochenplanung Produkt")).toBeHidden();
  await expect(
    page.getByRole("button", { name: /Meeting (starten|beenden)/ }),
  ).toBeHidden();
  await expect(space(page).locator(".vb-pulse")).toHaveCount(0);

  await page.keyboard.press("Escape");
  await expect(space(page)).toHaveCount(0);
  await expect(nav(page)).toBeVisible();

  await page.keyboard.press("Meta+Shift+N");
  await expect(space(page)).toBeVisible();
  await page.keyboard.press("Meta+Shift+N");
  await expect(space(page)).toHaveCount(0);

  await page.keyboard.press("Meta+Shift+N");
  await page.getByRole("button", { name: "Zurück zu Sokki" }).click();
  await expect(space(page)).toHaveCount(0);
});

test("tree, live preview, [[links]], checkboxes", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await page.setViewportSize({ width: 1120, height: 720 });
  await page.getByTestId("notes-space-door").click();
  // Closed folders show how many notes they hold.
  await expect(row(page, "Rezepte")).toContainText("2");
  await expect(row(page, "Einkaufsliste.md")).toBeVisible();
  await openPlanung(page);
  await expect(page.getByLabel("Pfad")).toHaveText(
    /Projekte.*Gartenhaus.*Planung/,
  );
  await expect(page.getByLabel("Titel")).toHaveValue("Planung");
  // Preview: the heading's ## hidden, a checked box, links without brackets.
  const h2 = editor(page).locator(".cm-h2", { hasText: "Offen" });
  await expect(h2).toBeVisible();
  await expect(h2).not.toContainText("##");
  await expect(editor(page).locator(".cm-task-box")).toHaveCount(3);
  await expect(editor(page).locator(".cm-task-box:checked")).toHaveCount(1);
  const link = editor(page).locator(".cm-wikilink", {
    hasText: "Angebote Holz",
  });
  await expect(link).toBeVisible();
  await expect(editor(page)).not.toContainText("[[Angebote");
  await expect(page.getByText(/\d+ Wörter · gespeichert/)).toBeVisible();
  await page.mouse.click(1000, 650);
  await page.screenshot({ path: `${SHOTS}/notizraum-de.png` });

  // A checkbox toggles in the file.
  await editor(page).locator(".cm-task-box").nth(1).click();
  await expect
    .poll(() =>
      page.evaluate(
        () => (window as any).__vault["Projekte/Gartenhaus/Planung.md"],
      ),
    )
    .toContain("- [x] Bei der Gemeinde");

  // A [[link]] opens its note.
  await editor(page)
    .locator(".cm-wikilink", { hasText: "Angebote Holz" })
    .click();
  await expect(page.getByLabel("Titel")).toHaveValue("Angebote Holz");
  await expect(
    row(page, "Projekte/Gartenhaus/Angebote Holz.md"),
  ).toHaveAttribute("aria-selected", "true");
});

test("typing saves the file; an outside edit shows at once", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "light", section: "meetings" });
  await openPlanung(page);
  await editor(page).click();
  await page.keyboard.press("Meta+ArrowDown");
  await page.keyboard.type("\nNeu: Regenrinne");
  await expect(page.getByText(/gespeichert/)).toBeVisible();
  await expect
    .poll(() =>
      page.evaluate(
        () => (window as any).__vault["Projekte/Gartenhaus/Planung.md"],
      ),
    )
    .toContain("Neu: Regenrinne");

  // Obsidian changes the open note: the editor follows.
  await page.evaluate(() =>
    (window as any).__vaultEdit(
      "Projekte/Gartenhaus/Planung.md",
      "Von außen geändert.\n",
    ),
  );
  await expect(editor(page)).toContainText("Von außen geändert.");
  // A new note from outside shows in the tree.
  await page.evaluate(() =>
    (window as any).__vaultEdit("Aus Obsidian.md", "x"),
  );
  await expect(row(page, "Aus Obsidian.md")).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/notizraum-hell-de.png` });
});

test("⌘K jumps to a note and finds text", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await page.getByTestId("notes-space-door").click();
  await page.keyboard.press("Meta+K");
  const dialog = page.getByRole("dialog", { name: "Notizen durchsuchen" });
  await expect(dialog).toBeVisible();
  // The space's own search, not Sokki's.
  await expect(page.locator("[data-section=search]")).toHaveCount(0);
  await page.keyboard.type("holz");
  const options = dialog.getByRole("option");
  await expect(options.first()).toContainText("Angebote Holz");
  await expect(dialog).toContainText("Im Text");
  await expect(dialog).toContainText("Holz bestellen");
  await page.screenshot({ path: `${SHOTS}/suche-de.png` });
  // A text hit opens the note at its line.
  await options.filter({ hasText: "Holz bestellen" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByLabel("Titel")).toHaveValue("Planung");

  await page.keyboard.press("Meta+K");
  await page.keyboard.type("brot");
  await page.keyboard.press("Enter");
  await expect(page.getByLabel("Titel")).toHaveValue("Brot");
  await expect(row(page, "Rezepte")).toHaveAttribute("aria-expanded", "true");
});

test("folders and notes: create, rename, move, delete", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await page.getByTestId("notes-space-door").click();
  const v = () =>
    page.evaluate(() => Object.keys((window as any).__vault).sort());

  // New folder at the top, named in place.
  await page.getByRole("button", { name: "Neuer Ordner" }).click();
  await page.keyboard.press("Meta+A");
  await page.keyboard.type("Garten\n");
  await expect(row(page, "Garten")).toBeVisible();

  // New note (⌘N): its title is selected for a name.
  await page.keyboard.press("Meta+N");
  await expect(page.getByLabel("Titel")).toBeFocused();
  await page.keyboard.type("Beete\n");
  await expect(row(page, "Beete.md")).toBeVisible();
  await page.keyboard.type("Tomaten an die Südwand");
  await expect.poll(v).toContain("Beete.md");

  // Drag the note onto the folder: it moves there.
  const from = await row(page, "Beete.md").boundingBox();
  const to = await row(page, "Garten").boundingBox();
  await page.mouse.move(from!.x + 30, from!.y + 10);
  await page.mouse.down();
  await page.mouse.move(to!.x + 30, to!.y + 12, { steps: 8 });
  await expect(row(page, "Garten")).toHaveClass(/outline/);
  await page.mouse.up();
  await expect(row(page, "Garten/Beete.md")).toBeVisible();
  await expect(page.getByLabel("Titel")).toHaveValue("Beete");
  await expect
    .poll(() => page.evaluate(() => (window as any).__vault["Garten/Beete.md"]))
    .toContain("Tomaten");

  // Rename from the menu.
  await row(page, "Garten/Beete.md").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Umbenennen" }).click();
  await page.keyboard.press("Meta+A");
  await page.keyboard.type("Gemüsebeete\n");
  await expect(row(page, "Garten/Gemüsebeete.md")).toBeVisible();
  await expect(page.getByLabel("Pfad")).toContainText("Gemüsebeete");

  // Delete the folder.
  await row(page, "Garten").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Löschen" }).click();
  await expect(row(page, "Garten")).toHaveCount(0);
  await expect.poll(v).not.toContain("Garten/Gemüsebeete.md");
  await expect(page.getByText("Wähle links eine Notiz")).toBeVisible();
});

test("English", async ({ page }) => {
  await open(page, { lang: "en", theme: "dark", section: "meetings" });
  await expect(page.getByTestId("notes-space-door")).toHaveText(/Notes\s*⇧⌘N/);
  await page.getByTestId("notes-space-door").click();
  await expect(page.getByText("Pick a note on the left")).toBeVisible();
});
