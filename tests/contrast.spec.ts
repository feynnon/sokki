import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";
import { lowContrast, describe, type Low } from "./contrast";

/**
 * Text has at least 4.5:1 contrast to its background, checked automatically
 * (docs/design/contrast.md; Robin, 2026-12-01). Measures what the browser
 * draws on the main window's pages, the dictation and word pills and the
 * meeting rows top right, in dark and light, at rest and with the pointer
 * on each button. Headless, made-up data.
 */

const THEMES = ["dark", "light"] as const;

/** Measures now, then with the pointer on each visible button. */
async function check(page: Page, hoverButtons = true): Promise<Low[]> {
  await page.waitForTimeout(400);
  const lows = await lowContrast(page);
  if (hoverButtons) {
    const buttons = page.locator("button:visible");
    const n = Math.min(await buttons.count(), 40);
    for (let i = 0; i < n; i++) {
      const b = buttons.nth(i);
      if (!(await b.isEnabled())) continue;
      await b.hover({ timeout: 1000, force: true }).catch(() => {});
      await page.waitForTimeout(160);
      for (const l of await lowContrast(page))
        lows.push({ ...l, where: `${l.where} (hover)` });
    }
    await page.mouse.move(0, 0);
  }
  // one line per pair, not per hover
  const seen = new Set<string>();
  return lows.filter((l) => {
    const k = `${l.text}|${l.fg}|${l.bg}`;
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
}

const SECTIONS = [
  "voice",
  "search",
  "meetings",
  "speakers",
  "vocabulary",
  "coach",
  "settings",
  "models",
];

for (const theme of THEMES) {
  for (const section of SECTIONS)
    test(`main window · ${section} · ${theme}`, async ({ page }) => {
      await open(page, { lang: "de", theme, section } as Scenario);
      await page.setViewportSize({ width: 1100, height: 760 });
      const lows = await check(page, section !== "models");
      expect(lows, describe(lows)).toEqual([]);
    });

  // The notes space with a note open (Notizraum A).
  test(`notes space · ${theme}`, async ({ page }) => {
    await open(page, { lang: "de", theme, section: "meetings" } as Scenario);
    await page.setViewportSize({ width: 1100, height: 760 });
    await page.getByTestId("notes-space-door").click();
    for (const p of [
      "Projekte",
      "Projekte/Gartenhaus",
      "Projekte/Gartenhaus/Planung.md",
    ])
      await page.locator(`[role=treeitem][data-path="${p}"]`).click();
    await page.locator(".notes-editor .cm-content").waitFor();
    const lows = await check(page, false);
    expect(lows, describe(lows)).toEqual([]);
  });

  test(`main window · recording · ${theme}`, async ({ page }) => {
    await open(page, { lang: "de", theme, recording: true });
    await page.setViewportSize({ width: 1100, height: 760 });
    const lows = await check(page, false);
    expect(lows, describe(lows)).toEqual([]);
  });

  const WORD: [string, string, Record<string, string>][] = [
    ["offer", "Tarnisio", {}],
    ["added", "Tarnisio", {}],
    ["kept", "Lumbra", {}],
    ["typo", "definately", { long: "definitely", lang: "en" }],
    ["typofix", "definately", { long: "definitely", lang: "en" }],
    [
      "english",
      "optimize",
      { long: "optimise", prefer: "british", lang: "en" },
    ],
    [
      "english_set",
      "optimise",
      { long: "optimize", prefer: "american", lang: "en" },
    ],
  ];
  for (const [kind, word, more] of WORD)
    test(`word pill · ${kind} · ${theme}`, async ({ page }) => {
      const { lang = "de", ...rest } = more;
      await open(page, {
        lang: lang as "de" | "en",
        theme,
        path: "/src/overlay/index.html",
      });
      await page.setViewportSize({ width: 640, height: 50 });
      await page.evaluate(
        (p) => {
          (window as any).__emit("overlay-word", p);
          (window as any).__emit("show-overlay", "word");
        },
        { kind, word, ...rest },
      );
      await expect(page.getByTestId("word-pill")).toBeVisible();
      const lows = await check(page);
      expect(lows, describe(lows)).toEqual([]);
    });

  for (const state of ["recording", "transcribing", "streaming"])
    test(`dictation pill · ${state} · ${theme}`, async ({ page }) => {
      await open(page, { lang: "de", theme, path: "/src/overlay/index.html" });
      await page.setViewportSize({ width: 392, height: 184 });
      await page.evaluate(
        (s) => (window as any).__emit("show-overlay", s),
        state,
      );
      const lows = await check(page);
      expect(lows, describe(lows)).toEqual([]);
    });
}

// The rows top right are always dark glass (meeting-events.md).
const now = Date.now() / 1000;
const ROWS = [
  {
    key: `${Math.round(now + 60)}|Wochenplanung`,
    title: "Wochenplanung",
    start: now + 60,
    end: now + 1860,
    service: "Zoom",
  },
];
const PROMPTS: [string, string][] = [
  [
    "call started",
    "/src/meeting-prompt/index.html?kind=started&screen=1&secs=45&key=option%2Bm&app=Zoom",
  ],
  ["auto", "/src/meeting-prompt/index.html?kind=auto&app="],
  ["call ended", "/src/meeting-prompt/index.html?kind=ended&secs=4&app=Zoom"],
  [
    "reminder",
    `/src/meeting-prompt/index.html?kind=reminder&key=option%2Bm&rows=${encodeURIComponent(JSON.stringify(ROWS))}`,
  ],
  ["indicator", "/src/meeting-indicator/index.html"],
];
for (const [name, path] of PROMPTS)
  for (const lang of ["de", "en"] as const)
    test(`meeting row · ${name} · ${lang}`, async ({ page }) => {
      await open(page, { lang, theme: "dark", path });
      await page.setViewportSize({ width: 488, height: 120 });
      const lows = await check(page);
      expect(lows, describe(lows)).toEqual([]);
    });
