import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Correcting a misheard word in a meeting (Robin, 2026-11-30, design A):
 * select a word in the summary or transcript, "Korrigieren ⌘E", a card with
 * this meeting / other meetings / Wörterbuch, then Undo. Fake app; the
 * company "Kolibri", heard as "Colibrie", is made up.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/fix-word";

const transcript = (w: string) =>
  [
    `[00:00] Mara: Morgen zusammen. Heute geht es um das Angebot für ${w}.`,
    `[02:15] Jonas: ${w} will die Lieferung bis Ende Januar, nicht früher.`,
    `[06:40] Lena: Dann brauchen wir die Preise von ${w} bis Freitag.`,
    "[09:12] Jonas: Die Kosten für den Katalog trägt die Agentur.",
    `[11:02] Mara: Ich schicke ${w} das Angebot am Montag.`,
  ].join("\n");

const summary = (w: string) =>
  `## Zusammenfassung\n\n- ${w} will die Lieferung bis Ende Januar.\n- Die Preise von ${w} werden bis Freitag gebraucht.\n- Die Kosten für den Katalog trägt die Agentur.\n\n## Aufgaben\n\n- [ ] **Mara**: Angebot an ${w} schicken, bis Montag\n- [ ] **Lena**: Preise zusammenstellen, bis Freitag\n\n## Entscheidungen\n\n- Lieferung erst Ende Januar.`;

const note = (w: string) => ({
  summary: summary(w),
  transcript: transcript(w),
  combined: "",
  cites: [
    { line: 2, lines: [1], start_s: [135] },
    { line: 3, lines: [2], start_s: [400] },
    { line: 8, lines: [4], start_s: [662] },
  ],
});

const rec = (id: string, title: string, daysAgo: number) => ({
  id,
  started_at: new Date(Date.now() - daysAgo * 86400000).toISOString(),
  duration_s: 24 * 60,
  status: { kind: "done" },
  tracks: ["mic.flac", "system.flac"],
  source_app: "Zoom",
  title,
  note_path: `/tmp/sokki-notes/${id}.md`,
  speakers: ["Mara", "Lena", "Jonas"],
  warnings: [],
  summary_missing: null,
  audio_deleted: false,
  online: true,
});

const places = (common: boolean) => ({
  title: 1,
  summary: 3,
  transcript: 4,
  others: [
    {
      id: "k3",
      title: "Erstes Gespräch mit Colibrie",
      started_at: new Date(Date.now() - 9 * 86400000).toISOString(),
      count: 4,
    },
  ],
  common_word: common,
});

async function meeting(page: Page, common = false) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    extra: {
      list_meetings: [
        rec("k1", "Angebot für Colibrie", 0),
        rec("k3", "Erstes Gespräch mit Colibrie", 9),
      ],
      get_meeting_note: note("Colibrie"),
      meeting_word_places: places(common),
      fix_meeting_word: { changed: 8, meetings: 1, undo: 7 },
      undo_fix_meeting_word: null,
    },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
}

/** Selects the `nth` "word" inside `part` (summary or transcript). */
async function select(page: Page, part: string, word: string, nth = 0) {
  await page.evaluate(
    ([part, word, nth]) => {
      const box = document.querySelector(`[data-fix-part="${part}"]`)!;
      const w = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
      let seen = 0;
      while (w.nextNode()) {
        const n = w.currentNode as Text;
        let i = n.data.indexOf(word as string);
        while (i !== -1) {
          if (seen++ === nth) {
            const r = document.createRange();
            r.setStart(n, i);
            r.setEnd(n, i + (word as string).length);
            const s = window.getSelection()!;
            s.removeAllRanges();
            s.addRange(r);
            return;
          }
          i = n.data.indexOf(word as string, i + 1);
        }
      }
      throw new Error("word not found");
    },
    [part, word, nth] as const,
  );
}

const fixArgs = (page: Page) =>
  page.evaluate(() =>
    (window as any).__args
      .filter((a: any) => a[0] === "fix_meeting_word")
      .map((a: any) => a[1].fix),
  );

test("a selected word offers Korrigieren ⌘E", async ({ page }) => {
  await meeting(page);
  await select(page, "summary", "Colibrie");
  const bar = page.locator("[data-fix-bar]");
  await expect(bar).toBeVisible();
  await expect(bar).toContainText("Korrigieren");
  await expect(bar).toContainText("⌘E");
  await page.screenshot({ path: `${SHOTS}/bar-de.png` });
  // A whole sentence is no word to correct.
  await page.evaluate(() => {
    const box = document.querySelector('[data-fix-part="summary"]')!;
    const s = window.getSelection()!;
    s.removeAllRanges();
    const r = document.createRange();
    r.selectNodeContents(box);
    s.addRange(r);
  });
  await expect(bar).toHaveCount(0);
});

test("the card fixes the word here and puts it in the Wörterbuch", async ({
  page,
}) => {
  await meeting(page);
  await select(page, "summary", "Colibrie", 1);
  await page.keyboard.press("Meta+e");
  const card = page.locator("[data-fix-card]");
  await expect(card).toBeVisible();
  await expect(card).toContainText("„Colibrie“ richtig schreiben");
  await expect(card).toContainText(
    "Stellen: 8 (Titel, Zusammenfassung, Transkript)",
  );
  await expect(card).toContainText(
    "Stellen: 4, in „Erstes Gespräch mit Colibrie“",
  );
  await expect(card.locator('input[name="here"]')).toBeChecked();
  await expect(card.locator('input[name="others"]')).toBeChecked();
  await expect(card.locator('input[name="dictionary"]')).toBeChecked();
  const field = card.getByRole("textbox");
  await expect(field).toHaveValue("Colibrie");
  await field.fill("Kolibri");
  await expect(card).toContainText(
    "Künftige Meetings und Diktate schreiben „Kolibri“, wenn sie „Colibrie“ hören.",
  );
  await page.screenshot({ path: `${SHOTS}/card-de.png` });
  // The note comes back corrected.
  await page.evaluate(
    (n) => ((window as any).__override = { get_meeting_note: n }),
    note("Kolibri"),
  );
  await page.keyboard.press("Enter");
  await expect(card).toHaveCount(0);
  expect(await fixArgs(page)).toEqual([
    {
      id: "k1",
      from: "Colibrie",
      to: "Kolibri",
      only: null,
      also: ["k3"],
      dictionary: true,
    },
  ]);
  const done = page.locator("[data-fix-done]");
  await expect(done).toContainText(
    "Korrigiert zu „Kolibri“ · Stellen: 8 · im Wörterbuch",
  );
  await expect(page.locator('[data-fix-part="summary"]')).toContainText(
    "Kolibri will die Lieferung",
  );
  await page.screenshot({ path: `${SHOTS}/done-de.png` });
  await page.keyboard.press("Meta+z");
  await expect(done).toHaveCount(0);
  const undo = await page.evaluate(() =>
    (window as any).__args.filter((a: any) => a[0] === "undo_fix_meeting_word"),
  );
  expect(undo).toEqual([["undo_fix_meeting_word", { undo: 7 }]]);
});

test("the done bar stands still under the mouse", async ({ page }) => {
  await page.clock.install();
  await meeting(page);
  await select(page, "summary", "Colibrie", 1);
  await page.keyboard.press("Meta+e");
  const card = page.locator("[data-fix-card]");
  await card.getByRole("textbox").fill("Kolibri");
  await page.evaluate(
    (n) => ((window as any).__override = { get_meeting_note: n }),
    note("Kolibri"),
  );
  await page.keyboard.press("Enter");
  const done = page.locator("[data-fix-done]");
  await expect(done).toBeVisible();
  await page.clock.runFor(2000);
  await done.hover();
  await page.clock.runFor(60_000);
  await expect(done).toBeVisible();
  await page.mouse.move(5, 5);
  // 6 s were left
  await page.clock.runFor(5500);
  await expect(done).toBeVisible();
  await page.clock.runFor(600);
  await expect(done).toHaveCount(0);
});

test("other meetings stay as they are when unticked", async ({ page }) => {
  await meeting(page);
  await select(page, "summary", "Colibrie");
  await page.locator("[data-fix-bar]").getByRole("button").click();
  const card = page.locator("[data-fix-card]");
  await card.getByRole("textbox").fill("Kolibri");
  await card.locator('input[name="others"]').uncheck();
  await card.getByRole("button", { name: /Ändern/ }).click();
  expect((await fixArgs(page))[0].also).toEqual([]);
});

test("right-click on a transcript word opens the card", async ({ page }) => {
  await meeting(page);
  await page.getByRole("tab", { name: "Transkript" }).click();
  // Right on "Colibrie": find its position from the text.
  const at = await page.evaluate(() => {
    const box = document.querySelector('[data-fix-part="transcript"]')!;
    const w = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
    while (w.nextNode()) {
      const n = w.currentNode as Text;
      const i = n.data.indexOf("Preise von Colibrie");
      if (i !== -1) {
        const r = document.createRange();
        r.setStart(n, i + 12);
        r.setEnd(n, i + 14);
        const b = r.getBoundingClientRect();
        return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
      }
    }
    return null;
  });
  expect(at).toBeTruthy();
  await page.mouse.click(at!.x, at!.y, { button: "right" });
  const card = page.locator("[data-fix-card]");
  await expect(card).toBeVisible();
  await expect(card.getByRole("textbox")).toHaveValue("Colibrie");
  await card.getByRole("textbox").fill("Kolibri");
  await card.locator('input[name="here"]').uncheck();
  await expect(card).toContainText("Nur die markierte Stelle");
  await page.keyboard.press("Enter");
  // The third "Colibrie" of the transcript (lines 1, 2, 3).
  expect((await fixArgs(page))[0].only).toEqual({
    part: "transcript",
    index: 2,
  });
});

test("a common word changes only the selected place", async ({ page }) => {
  await meeting(page, true);
  await select(page, "summary", "Kosten");
  await page.keyboard.press("Meta+e");
  const card = page.locator("[data-fix-card]");
  await expect(card.locator('input[name="here"]')).not.toBeChecked();
  await expect(card.locator('input[name="others"]')).not.toBeChecked();
  await expect(card.locator('input[name="dictionary"]')).not.toBeChecked();
  await card.getByRole("textbox").fill("Posten");
  await page.keyboard.press("Enter");
  const args = (await fixArgs(page))[0];
  expect(args.only).toEqual({ part: "summary", index: 0 });
  expect(args.dictionary).toBe(false);
  expect(args.also).toEqual([]);
});

test("Escape closes the card without a change", async ({ page }) => {
  await meeting(page);
  await select(page, "summary", "Colibrie");
  await page.keyboard.press("Meta+e");
  await expect(page.locator("[data-fix-card]")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-fix-card]")).toHaveCount(0);
  expect(await fixArgs(page)).toEqual([]);
});
