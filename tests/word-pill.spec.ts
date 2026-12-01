import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The dictionary pill (src-tauri/src/dictionary.rs): after a typed word the Mac
 * underlines, the overlay offers to add it to the Wörterbuch; one click (or
 * ⌃⌥W) does it, and an added or kept word shows with an Undo. Headless, with a
 * fake app behind the overlay page; the words are made up. Screenshots land in
 * test-results/word-pill/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/word-pill";

/** The pill's window (OVERLAY_WORD_WIDTH x OVERLAY_HEIGHT in overlay.rs). */
const WINDOW = { width: 640, height: 50 };

async function showPill(
  page: Page,
  kind:
    | "offer"
    | "added"
    | "kept"
    | "typo"
    | "typofix"
    | "english"
    | "english_set"
    | "judged_fix"
    | "judged_add"
    | "judged_many",
  word: string,
  theme: "dark" | "light" = "dark",
  more: {
    long?: string;
    prefer?: string;
    lang?: string;
    fixes?: number;
    words?: number;
  } = {},
) {
  const { lang = "de", ...rest } = more;
  await open(page, { lang, theme, path: "/src/overlay/index.html" });
  await page.setViewportSize(WINDOW);
  await page.evaluate(
    (p) => {
      (window as any).__emit("overlay-word", p);
      (window as any).__emit("show-overlay", "word");
    },
    { kind, word, ...rest },
  );
  await expect(page.getByTestId("word-pill")).toBeVisible();
  await page.waitForTimeout(300);
}

async function calls(page: Page) {
  return page.evaluate(() => (window as any).__args as [string, any][]);
}

test("offers the word, and one click adds it", async ({ page }) => {
  await showPill(page, "offer", "Tarnisio");
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("Tarnisio ins Wörterbuch?");
  await expect(pill).toContainText("⌃⌥W");
  await page.screenshot({ path: `${SHOTS}/1-offer-dark.png` });
  // the whole pill fits its window
  const box = await pill.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(WINDOW.width);
  await page.getByRole("button", { name: "Hinzufügen", exact: true }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_add_word",
    { word: "Tarnisio" },
  ]);
});

test("the X never offers the word again", async ({ page }) => {
  await showPill(page, "offer", "Quorbit");
  await page.getByRole("button", { name: "Nicht hinzufügen" }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_decline_word",
    { word: "Quorbit" },
  ]);
});

test("an added word shows with an Undo", async ({ page }) => {
  await showPill(page, "added", "Tarnisio", "light");
  await expect(page.getByTestId("word-pill")).toContainText(
    "Tarnisio im Wörterbuch",
  );
  await page.screenshot({ path: `${SHOTS}/2-added-light.png` });
  await page.getByRole("button", { name: "Rückgängig" }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_remove_word",
    { word: "Tarnisio" },
  ]);
});

test("a fix undone with Backspace shows the word kept", async ({ page }) => {
  await showPill(page, "kept", "Lumbra");
  await expect(page.getByTestId("word-pill")).toContainText(
    "Lumbra bleibt so, im Wörterbuch",
  );
  await page.screenshot({ path: `${SHOTS}/3-kept-dark.png` });
});

test("a long word still fits its window", async ({ page }) => {
  await showPill(page, "offer", "Donaudampfschifffahrtsgesellschaft");
  const box = await page.getByTestId("word-pill").boundingBox();
  expect(box!.width).toBeLessThanOrEqual(WINDOW.width);
  await expect(
    page.getByRole("button", { name: "Hinzufügen", exact: true }),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/4-long-word.png` });
});

test("the pill stays while the mouse is over it", async ({ page }) => {
  await showPill(page, "offer", "Tarnisio");
  const pill = page.getByTestId("word-pill");
  await pill.hover();
  await page.mouse.move(0, 0);
  const got = (await calls(page)).filter(([c]) => c === "word_pill_hover");
  expect(got).toEqual([
    ["word_pill_hover", { over: true }],
    ["word_pill_hover", { over: false }],
  ]);
});

test("a short word can become an abbreviation from the pill", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    path: "/src/overlay/index.html",
  });
  await page.setViewportSize(WINDOW);
  await page.evaluate(() => {
    (window as any).__emit("overlay-word", {
      kind: "offer",
      word: "eig",
      long: "eigentlich",
    });
    (window as any).__emit("show-overlay", "word");
  });
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("eig ins Wörterbuch?");
  await page.screenshot({ path: `${SHOTS}/5-abbrev-offer.png` });
  await page.getByRole("button", { name: "Abkürzung …" }).click();
  await expect(pill).toContainText("eig → eigentlich");
  await page.screenshot({ path: `${SHOTS}/6-abbrev-confirm.png` });
  await page.getByRole("button", { name: "Sichern" }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_make_abbreviation",
    { short: "eig", long: "eigentlich" },
  ]);
  const box = await pill.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(WINDOW.width);
});

test("an abbreviation just set shows with an Undo", async ({ page }) => {
  await showPill(page, "abbrev" as any, "eig");
  await page.evaluate(() => {
    (window as any).__emit("overlay-word", {
      kind: "abbrev",
      word: "eig",
      long: "eigentlich",
    });
  });
  await expect(page.getByTestId("word-pill")).toContainText(
    "eig → eigentlich, ab jetzt",
  );
  await page.screenshot({ path: `${SHOTS}/7-abbrev-set.png` });
  await page.getByRole("button", { name: "Rückgängig" }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_remove_abbreviation",
    { short: "eig" },
  ]);
});

test("the word can be corrected in the Wörterbuch first", async ({ page }) => {
  await showPill(page, "offer", "omarchy");
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("⌃⌥W");
  await expect(pill).toContainText("⌃⌥E");
  await page.screenshot({ path: `${SHOTS}/8-edit-offer.png` });
  const box = await pill.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(WINDOW.width);
  // no "…" after it (Robin, 30.11.2026: "no need for that")
  await page.getByRole("button", { name: "Bearbeiten", exact: true }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_edit_word",
    { word: "omarchy" },
  ]);
});

// ---- Spelling variant, likely typo or new word (Robin's pick A, third round, 30.11.2026)

test("a new word says so", async ({ page }) => {
  await showPill(page, "offer", "Quorbit", "dark", { lang: "en" });
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("New word");
  await expect(pill).toContainText("Add Quorbit to Vocabulary?");
  await expect(
    page.getByRole("button", { name: "Edit", exact: true }),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/10-new-word.png` });
});

test("a likely typo offers the known word first, and the word as typed", async ({
  page,
}) => {
  await showPill(page, "typo", "definately", "dark", {
    long: "definitely",
    lang: "en",
  });
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("Typo?");
  const known = page.getByRole("button", { name: /definitely\s*known word/ });
  const typed = page.getByRole("button", { name: /definately\s*as you typed/ });
  await expect(known).toHaveClass(/go/);
  await expect(known).toContainText("⌃⌥W");
  await expect(typed).toContainText("⌃⌥E");
  const box = await pill.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(WINDOW.width);
  await page.screenshot({ path: `${SHOTS}/11-typo.png` });
  await known.click();
  await typed.click();
  const got = await calls(page);
  expect(got).toContainEqual([
    "dictionary_fix_typo",
    { typed: "definately", fix: "definitely" },
  ]);
  expect(got).toContainEqual(["dictionary_add_word", { word: "definately" }]);
});

test("British or American: American first, the one typed more is blue", async ({
  page,
}) => {
  await showPill(page, "english", "optimize", "dark", {
    long: "optimise",
    prefer: "british",
    lang: "en",
  });
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("English spelling");
  await expect(pill).toContainText("Write English as");
  const buttons = pill.locator("button.wbtn");
  await expect(buttons.nth(0)).toContainText("American");
  await expect(buttons.nth(0)).toContainText("optimize");
  await expect(buttons.nth(1)).toContainText("British");
  await expect(buttons.nth(1)).toHaveClass(/go/);
  await expect(buttons.nth(1)).toContainText("⌃⌥W");
  await expect(buttons.nth(0)).toContainText("⌃⌥E");
  const box = await pill.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(WINDOW.width);
  await page.screenshot({ path: `${SHOTS}/12-english.png` });
  await buttons.nth(0).click();
  await page.getByRole("button", { name: "Don't add" }).click();
  const got = await calls(page);
  expect(got).toContainEqual([
    "dictionary_set_english",
    { choice: "american", us: "optimize", gb: "optimise" },
  ]);
  expect(got).toContainEqual([
    "dictionary_set_english",
    { choice: "both", us: "optimize", gb: "optimise" },
  ]);
});

test("after a choice the pill says what happens from now on, with Undo", async ({
  page,
}) => {
  await showPill(page, "english_set", "optimise", "dark", {
    long: "optimize",
    prefer: "american",
    lang: "en",
  });
  await expect(page.getByTestId("word-pill")).toContainText(
    "American English from now on: optimise → optimize",
  );
  await page.screenshot({ path: `${SHOTS}/13-english-set.png` });
  await page.getByRole("button", { name: "Undo" }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_set_english",
    { choice: null, us: "optimise", gb: "optimize" },
  ]);

  await showPill(page, "typofix", "definately", "dark", {
    long: "definitely",
    lang: "en",
  });
  await expect(page.getByTestId("word-pill")).toContainText(
    "Sokki fixes definately → definitely from now on",
  );
  await page.screenshot({ path: `${SHOTS}/14-typo-fixed.png` });
  await page.getByRole("button", { name: "Undo" }).click();
  expect(await calls(page)).toContainEqual([
    "dictionary_remove_typo_fix",
    { typed: "definately" },
  ]);
});

// After the word judge checked the words of a pause (word_judge.rs): what it learned,
// with Undo (Robin, 01.12.2026: "Dann kann der User das noch live revoken").
test("a typo the language model fixed shows with Undo", async ({ page }) => {
  await showPill(page, "judged_fix", "morgne", "dark", { long: "morgen" });
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("TippfehlerGelernt: morgne → morgen");
  await page.screenshot({ path: `${SHOTS}/15-judged-fix.png` });
  await page.getByRole("button", { name: "Rückgängig" }).click();
  expect(await calls(page)).toContainEqual([
    "word_judge_undo_on_pill",
    { word: "morgne" },
  ]);
});

test("a new word the language model kept shows with Edit and Undo", async ({
  page,
}) => {
  await showPill(page, "judged_add", "quorbit", "light", { long: "Quorbit" });
  const pill = page.getByTestId("word-pill");
  await expect(pill).toContainText("Neues WortGelernt: Quorbit");
  await page.screenshot({ path: `${SHOTS}/16-judged-new-word.png` });
  await page.getByRole("button", { name: "Bearbeiten" }).click();
  expect(await calls(page)).toContainEqual([
    "word_judge_edit",
    { word: "quorbit" },
  ]);
  await page.getByRole("button", { name: "Rückgängig" }).click();
  expect(await calls(page)).toContainEqual([
    "word_judge_undo_on_pill",
    { word: "quorbit" },
  ]);
});

test("several learned words show as a count, Show opens the list", async ({
  page,
}) => {
  await showPill(page, "judged_many", "", "dark", { fixes: 2, words: 1 });
  await expect(page.getByTestId("word-pill")).toContainText(
    "Wörter gelernt: 3",
  );
  await page.screenshot({ path: `${SHOTS}/17-judged-many.png` });
  await page.getByRole("button", { name: "Zeigen" }).click();
  expect((await calls(page)).map((c) => c[0])).toContain("word_judge_show");
});

test("a bar shows how long the pill stays", async ({ page }) => {
  await showPill(page, "offer", "Quorbit", "dark", { lang: "en" });
  const bar = page.getByTestId("word-pill-time");
  await expect(bar).toBeVisible();
  const anim = () =>
    bar.evaluate((el) => {
      const cs = getComputedStyle(el);
      return {
        duration: cs.animationDuration,
        state: cs.animationPlayState,
      };
    });
  expect(await anim()).toEqual({ duration: "5s", state: "running" });
  // standing still under the mouse: tests/hover-freezes.spec.ts
});
