import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Every button in the rows top right lights up under the mouse (Robin
 * 2026-12-08: "when I hover over the settings button there, I see no
 * button highlighting … that makes the banner seem broken to me").
 *
 * The window is never key, so CSS `:hover` never fires while another app is
 * in front. The app checks the mouse against the buttons the page sent
 * (`pointer_areas`) and says which one it is on (`pointer-button`, its
 * index); the page marks it `data-hover` (main.tsx `useButtonHover`).
 * Headless, with the fake app; screenshots in test-results/banner-hover/.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/banner-hover";
const now = Date.now() / 1000;
const reminderRows = JSON.stringify([
  {
    key: `${Math.round(now + 150)}|Wochenplanung`,
    title: "Wochenplanung Herbstaktion",
    start: now + 150,
    end: now + 150 + 3600,
    service: "Meet",
  },
]);

/** Each row kind, its window and the buttons in page order. */
const KINDS = {
  reminder: {
    path: `kind=reminder&key=option%2Bm&rows=${encodeURIComponent(reminderRows)}`,
    size: { width: 488, height: 108 },
    buttons: ["auto-close", "reminder-gear", "reminder-go", "reminder-screen"],
  },
  started: {
    path: "kind=started&screen=1&secs=45&key=option%2Bm&app=Zoom",
    size: { width: 488, height: 108 },
    buttons: ["auto-close", "reminder-gear", "reminder-go", "reminder-screen"],
  },
  ended: {
    path: "kind=ended&secs=4&app=Zoom",
    size: { width: 488, height: 84 },
    buttons: ["ended-stop", "reminder-go"],
  },
  chat: {
    path: "kind=chat&secs=20&app=Meet",
    size: { width: 488, height: 84 },
    buttons: ["auto-close", "reminder-gear", "reminder-go"],
  },
  auto: {
    path: "kind=auto&secs=20&app=",
    size: { width: 380, height: 92 },
    buttons: ["auto-close", "auto-switch"],
  },
} as const;

const openKind = async (page: Page, kind: keyof typeof KINDS) => {
  const k = KINDS[kind];
  await open(page, {
    lang: "de",
    theme: "dark",
    path: `/src/meeting-prompt/index.html?${k.path}`,
  });
  await page.setViewportSize(k.size);
  // The page sent its buttons (the app hit-tests against these).
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          ((window as any).__args as [string, any][]).filter(
            ([c]) => c === "pointer_areas",
          ).length,
      ),
    )
    .toBeGreaterThan(0);
};

const emit = (page: Page, button: number | null) =>
  page.evaluate((b) => (window as any).__emit("pointer-button", b), button);

/** The button's look that hover changes. */
const look = (page: Page, cls: string) =>
  page
    .locator(`button.${cls}`)
    .first()
    .evaluate((b) => {
      const s = getComputedStyle(b);
      return `${s.backgroundColor}|${s.borderColor}|${s.color}`;
    });

for (const kind of Object.keys(KINDS) as (keyof typeof KINDS)[])
  test(`${kind}: the button the app names lights up, the others don't`, async ({
    page,
  }) => {
    await openKind(page, kind);
    const { buttons } = KINDS[kind];
    // The X shows with the row hover; tell the page the mouse is on the
    // row so it can be measured too.
    await page.evaluate(() => {
      (window as any).__emit("meeting-prompt-hover", true);
      (window as any).__emit("meeting-reminder-hover", 0);
    });
    await expect(page.locator("button")).toHaveCount(buttons.length);
    // Transitions off, so the colours are read at their end.
    await page.addStyleTag({ content: "*{transition:none!important}" });
    const rest = await Promise.all(buttons.map((b) => look(page, b)));
    for (let i = 0; i < buttons.length; i++) {
      await emit(page, i);
      await expect(
        page.locator(`button.${buttons[i]}`).first(),
      ).toHaveAttribute("data-hover", "");
      expect(await look(page, buttons[i])).not.toBe(rest[i]);
      for (let j = 0; j < buttons.length; j++)
        if (j !== i) expect(await look(page, buttons[j])).toBe(rest[j]);
    }
    await emit(page, null);
    await expect(page.locator("button[data-hover]")).toHaveCount(0);
    for (let i = 0; i < buttons.length; i++)
      expect(await look(page, buttons[i])).toBe(rest[i]);
  });

// Pictures for the canvas: the call row and the reminder, each button lit.
for (const kind of ["reminder", "started", "chat"] as const)
  test(`pictures: ${kind}, each button under the mouse`, async ({ page }) => {
    await openKind(page, kind);
    await page.addStyleTag({ content: "*{transition:none!important}" });
    await page.evaluate(() => {
      (window as any).__emit("meeting-prompt-hover", true);
      (window as any).__emit("meeting-reminder-hover", 0);
    });
    await page.screenshot({ path: `${SHOTS}/${kind}-rest-de.png` });
    const names = KINDS[kind].buttons;
    for (let i = 1; i < names.length; i++) {
      await emit(page, i);
      await page.screenshot({
        path: `${SHOTS}/${kind}-${names[i]}-de.png`,
      });
    }
  });
