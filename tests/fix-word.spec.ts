import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Correcting a misheard word where you read it (Robin, 2026-12-16, design A
 * "click fixes, the time mark jumps"): a word under the mouse gets a dotted
 * line, a click opens the field with the other heard forms ticked, Enter
 * fixes everywhere and adds the rule. Selecting and ⌘E, right-click and
 * dictations work too. Fake app; the company "Kolibri", heard as
 * "Colibrie" (and "Colibri", "Koli Brie"), is made up.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/fix-word";

const transcript = (w: string) =>
  [
    `[00:00] Mara: Morgen zusammen. Heute geht es um das Angebot für ${w}.`,
    `[02:15] Jonas: ${w} will die Lieferung bis Ende Januar, nicht früher.`,
    `[06:40] Lena: Dann brauchen wir die Preise von ${w} bis Freitag.`,
    "[09:12] Jonas: Die Kosten für den Katalog trägt die Agentur, Koli Brie zahlt.",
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
      // "Calibri" twice there: counted only once it is ticked.
      variants: [0, 0, 2],
    },
  ],
  common_word: common,
  variants: common
    ? []
    : [
        { word: "Koli Brie", sure: true, count: 1 },
        { word: "Colibri", sure: true, count: 1 },
        // A real word of its own may be meant: shown, not ticked.
        { word: "Calibri", sure: false, count: 1 },
      ],
});

async function meeting(page: Page, common = false, n = note("Colibrie")) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    extra: {
      list_meetings: [
        rec("k1", "Angebot für Colibrie", 0),
        rec("k3", "Erstes Gespräch mit Colibrie", 9),
      ],
      get_meeting_note: n,
      meeting_word_places: places(common),
      fix_meeting_word: { changed: 10, meetings: 2, undo: 7 },
      undo_fix_meeting_word: null,
      dictation_word_places: {
        title: 0,
        summary: 0,
        transcript: 1,
        others: [],
        common_word: false,
        variants: [],
      },
      fix_dictation_word: { changed: 1, meetings: 0, undo: 9 },
    },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
}

/** The middle of the `nth` `word` inside `scope`, in page coordinates. */
async function wordAt(page: Page, scope: string, word: string, nth = 0) {
  const at = await page.evaluate(
    ([scope, word, nth]) => {
      const box = document.querySelector(scope as string)!;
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
            const b = r.getBoundingClientRect();
            return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
          }
          i = n.data.indexOf(word as string, i + 1);
        }
      }
      return null;
    },
    [scope, word, nth] as const,
  );
  expect(at, `${word} in ${scope}`).toBeTruthy();
  return at!;
}

async function clickWord(page: Page, scope: string, word: string, nth = 0) {
  // Point first: the dotted line says the page has settled under the word.
  let at = await wordAt(page, scope, word, nth);
  await page.mouse.move(at.x, at.y);
  await expect(page.locator("[data-fix-hover]")).toBeVisible();
  at = await wordAt(page, scope, word, nth);
  await page.mouse.click(at.x, at.y);
}

const SUMMARY = '[data-fix-part="summary"]';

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

test("the app and the backend number a word's places alike", async ({
  page,
}) => {
  // The same numbers as `overlapping_places_keep_their_index_and_are_replaced_once`
  // (crates/meeting-core/src/fix_word.rs): the index of a picked place is
  // what the backend replaces.
  await meeting(page);
  const counts = await page.evaluate(async () => {
    const m = await import("/src/components/settings/meetings/FixWord.tsx");
    return [
      m.countWord("ja ja ja ja ja", "ja ja"),
      m.countWord("Ja ja ja", "ja ja"),
    ];
  });
  expect(counts).toEqual([4, 2]);
});

test("of places that overlap, the selected one is changed", async ({
  page,
}) => {
  const n = note("ja ja ja");
  await meeting(page, true, n);
  await select(page, "summary", "ja ja", 1);
  await page.keyboard.press("Meta+e");
  const card = page.locator("[data-fix-card]");
  await card.getByRole("textbox").fill("na gut");
  await page.keyboard.press("Enter");
  const args = (await fixArgs(page))[0];
  expect(args.only).toEqual({ part: "summary", index: 1 });
});

test("a word under the mouse shows it can be fixed", async ({ page }) => {
  await meeting(page);
  const at = await wordAt(page, SUMMARY, "Colibrie");
  await page.mouse.move(at.x, at.y);
  await expect(page.locator("[data-fix-hover]")).toBeVisible();
  await expect(page.locator("[data-fix-hint]")).toHaveText(
    "Klicken zum Korrigieren",
  );
  await page.screenshot({ path: `${SHOTS}/hover-de.png` });
  await page.mouse.move(5, 5);
  await expect(page.locator("[data-fix-hover]")).toHaveCount(0);
});

test("a click on the word fixes it everywhere and adds the rule", async ({
  page,
}) => {
  await meeting(page);
  await clickWord(page, SUMMARY, "Colibrie", 1);
  const card = page.locator("[data-fix-card]");
  await expect(card).toBeVisible();
  await expect(card).toContainText("„Colibrie“ richtig schreiben");
  await expect(card.locator("[data-fix-variants]")).toContainText(
    "Auch so gehört:",
  );
  await expect(
    card.getByRole("button", { name: "Koli Brie 1×" }),
  ).toHaveAttribute("aria-pressed", "true");
  await expect(card.locator("[data-fix-line]")).toHaveText(
    "Stellen hier: 10 · in älteren Meetings: 4 · ab jetzt immer so",
  );
  const field = card.getByRole("textbox");
  await expect(field).toHaveValue("Colibrie");
  await field.fill("Kolibri");
  await page.screenshot({ path: `${SHOTS}/card-de.png` });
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
      variants: ["Koli Brie", "Colibri"],
    },
  ]);
  const done = page.locator("[data-fix-done]");
  await expect(done).toContainText(
    "Korrigiert zu „Kolibri“ · Stellen: 10 in 2 Meetings · ab jetzt immer so",
  );
  await expect(done.locator("[data-fix-rule]")).toHaveText("Regel ansehen");
  await expect(page.locator(SUMMARY)).toContainText(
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

test("Regel ansehen opens the Wörterbuch", async ({ page }) => {
  await meeting(page);
  await clickWord(page, SUMMARY, "Colibrie");
  await page.locator("[data-fix-card]").getByRole("textbox").fill("Kolibri");
  await page.keyboard.press("Enter");
  await page.locator("[data-fix-rule]").click();
  await expect(page.getByRole("heading", { name: "Wörterbuch" })).toBeVisible();
});

test("Nur hier changes one place and teaches nothing", async ({ page }) => {
  await meeting(page);
  await clickWord(page, SUMMARY, "Colibrie", 1);
  const card = page.locator("[data-fix-card]");
  await card.getByRole("textbox").fill("Kolibri");
  await card.getByRole("button", { name: "Nur hier" }).click();
  expect(await fixArgs(page)).toEqual([
    {
      id: "k1",
      from: "Colibrie",
      to: "Kolibri",
      only: { part: "summary", index: 1 },
      also: [],
      dictionary: false,
      variants: [],
    },
  ]);
  await expect(page.locator("[data-fix-rule]")).toHaveCount(0);
});

test("an unticked heard form stays as it is", async ({ page }) => {
  await meeting(page);
  await clickWord(page, SUMMARY, "Colibrie");
  const card = page.locator("[data-fix-card]");
  await card.getByRole("textbox").fill("Kolibri");
  await card.getByRole("button", { name: "Koli Brie 1×" }).click();
  await expect(card.locator("[data-fix-line]")).toContainText(
    "Stellen hier: 9",
  );
  await page.keyboard.press("Enter");
  expect((await fixArgs(page))[0].variants).toEqual(["Colibri"]);
});

test("an unsure heard form is shown unticked until ticked", async ({
  page,
}) => {
  await meeting(page);
  await clickWord(page, SUMMARY, "Colibrie");
  const card = page.locator("[data-fix-card]");
  const unsure = card.getByRole("button", { name: "Calibri 1×" });
  await expect(unsure).toHaveAttribute("aria-pressed", "false");
  await expect(card.locator("[data-fix-line]")).toContainText(
    "Stellen hier: 10",
  );
  await card.getByRole("textbox").fill("Kolibri");
  await unsure.click();
  await expect(unsure).toHaveAttribute("aria-pressed", "true");
  await expect(card.locator("[data-fix-line]")).toHaveText(
    "Stellen hier: 11 · in älteren Meetings: 6 · ab jetzt immer so",
  );
  await page.keyboard.press("Enter");
  expect((await fixArgs(page))[0].variants).toEqual([
    "Koli Brie",
    "Colibri",
    "Calibri",
  ]);
});

test("on the right word Überall fixes only its heard forms", async ({
  page,
}) => {
  await meeting(page);
  await clickWord(page, SUMMARY, "Colibrie");
  const card = page.locator("[data-fix-card]");
  await expect(card.getByRole("button", { name: "Nur hier" })).toBeDisabled();
  await page.keyboard.press("Enter");
  expect(await fixArgs(page)).toEqual([
    {
      id: "k1",
      from: "Colibrie",
      to: "Colibrie",
      only: null,
      also: ["k3"],
      dictionary: true,
      variants: ["Koli Brie", "Colibri"],
    },
  ]);
});

test("a click on the point no longer jumps, the time mark does", async ({
  page,
}) => {
  await meeting(page);
  const point = page.locator("[data-cited]").first();
  // Beside the words: nothing happens.
  const box = (await point.boundingBox())!;
  await page.mouse.click(box.x + box.width - 4, box.y + box.height / 2);
  await expect(
    page.getByRole("tab", { name: "AI-Zusammenfassung" }),
  ).toHaveAttribute("aria-selected", "true");
  await expect(page.locator("[data-fix-card]")).toHaveCount(0);
  const mark = point.locator("[data-cite-mark]");
  await mark.hover();
  const tip = point.locator("[data-cite-tip]");
  await expect(tip).toBeVisible();
  await expect(tip).toHaveText("Im Transkript zeigen");
  await page.screenshot({ path: `${SHOTS}/mark-de.png` });
  await mark.click();
  await expect(page.locator("[data-focused]").first()).toBeVisible();
});

test("a word in the quoted passage opens the field there", async ({ page }) => {
  await meeting(page);
  await page.locator("[data-cited]").first().hover();
  const quote = page.locator("[data-quote]");
  await expect(quote).toBeVisible();
  await clickWord(
    page,
    '[data-quote] [data-fix-part="transcript"]',
    "Colibrie",
  );
  const card = page.locator("[data-fix-card]");
  await expect(card).toBeVisible();
  // The quote made room for the field.
  await expect(quote).toHaveCount(0);
  await card.getByRole("textbox").fill("Kolibri");
  await card.getByRole("button", { name: "Nur hier" }).click();
  // Transcript line 1 holds the second "Colibrie" of the transcript.
  expect((await fixArgs(page))[0].only).toEqual({
    part: "transcript",
    index: 1,
  });
});

test("a word in a quoted line counts the speaker before it", async ({
  page,
}) => {
  // Second review, 16.12.2026: the line's "[06:40] Lena: " holds a "Lena"
  // too, and the backend counts it. The second "Lena" of the transcript is
  // the spoken one.
  const n = note("Colibrie");
  n.transcript = n.transcript.replace(
    "Lena: Dann brauchen wir",
    "Lena: Lena braucht",
  );
  await meeting(page, false, n);
  await page.locator("[data-cited]").nth(1).hover();
  await expect(page.locator("[data-quote]")).toBeVisible();
  await clickWord(page, '[data-quote] [data-fix-part="transcript"]', "Lena");
  const card = page.locator("[data-fix-card]");
  await card.getByRole("textbox").fill("Lea");
  await card.getByRole("button", { name: "Nur hier" }).click();
  expect((await fixArgs(page))[0].only).toEqual({
    part: "transcript",
    index: 1,
  });
});

test("a double click selects the word to copy it", async ({ page }) => {
  await meeting(page);
  const at = await wordAt(page, SUMMARY, "Colibrie");
  await page.mouse.dblclick(at.x, at.y);
  await expect(page.locator("[data-fix-card]")).toHaveCount(0);
  expect(await page.evaluate(() => window.getSelection()!.toString())).toBe(
    "Colibrie",
  );
  await expect(page.locator("[data-fix-bar]")).toContainText("Korrigieren");
});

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
  await card.getByRole("button", { name: "Nur hier" }).click();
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
  await expect(card.locator("[data-fix-line]")).toHaveText(
    "Ein gängiges Wort: Enter ändert nur diese Stelle.",
  );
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

test("a word in a dictation is fixed the same way", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "history",
    extra: {
      dictation_word_places: {
        title: 0,
        summary: 0,
        transcript: 1,
        others: [],
        common_word: false,
        variants: [],
      },
      fix_dictation_word: { changed: 1, meetings: 0, undo: 9 },
    },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await clickWord(page, '[data-dictation="3"] [data-fix-part]', "Folien");
  const card = page.locator("[data-fix-card]");
  await expect(card).toBeVisible();
  await expect(card.locator("[data-fix-line]")).toHaveText(
    "Stellen in diesem Diktat: 1 · ab jetzt immer so",
  );
  await card.getByRole("textbox").fill("Slides");
  await page.screenshot({ path: `${SHOTS}/dictation-de.png` });
  await page.keyboard.press("Enter");
  const args = await page.evaluate(() =>
    (window as any).__args
      .filter((a: any) => a[0] === "fix_dictation_word")
      .map((a: any) => a[1].fix),
  );
  expect(args).toEqual([
    {
      id: 3,
      from: "Folien",
      to: "Slides",
      only: null,
      dictionary: true,
      variants: [],
    },
  ]);
  await expect(page.locator("[data-fix-done]")).toContainText(
    "Korrigiert zu „Slides“ · Stellen: 1 · ab jetzt immer so",
  );
});
