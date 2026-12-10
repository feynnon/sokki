import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * When no app reads a dictation within 12 s (paste_tx, 2026-12-10), Sokki
 * leaves the text on the clipboard and raises PasteUnconfirmed: the pill and
 * the window's toast show it, and the menu bar's line opens the list. And Settings › Sharing lists the
 * computer figures an error report carries. Fake app, made-up data.
 * Screenshots land in test-results/paste-unconfirmed/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/paste-unconfirmed";

const NOTICE = {
  code: "PasteUnconfirmed",
  level: "warning",
  source: "dictation",
  detail: null,
  resets_at: null,
};

async function pill(page: Page, lang: string) {
  await open(page, { lang, theme: "dark", path: "/src/overlay/index.html" });
  await page.setViewportSize({ width: 320, height: 50 });
  await page.evaluate((n) => {
    (window as any).__emit("overlay-notice", n);
    (window as any).__emit("show-overlay", "notice");
  }, NOTICE);
}

test("the pill names the notice", async ({ page }) => {
  await pill(page, "de");
  await expect(
    page.locator(".nlabel:not(.nprobe)", {
      hasText: "Text in der Zwischenablage",
    }),
  ).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({
    path: `${SHOTS}/pille-de.png`,
    omitBackground: true,
  });
  await pill(page, "en");
  await expect(
    page.locator(".nlabel:not(.nprobe)", {
      hasText: "Text Is on the Clipboard",
    }),
  ).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/pill-en.png`, omitBackground: true });
});

test("the window shows it as a toast, and the menu bar opens the list", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await page.waitForTimeout(600);
  await page.evaluate((n) => {
    (window as any).__emit("notices-changed", { notices: [n], raised: n });
  }, NOTICE);
  await expect(
    page
      .getByText("Die App hat den Text nicht rechtzeitig übernommen", {
        exact: false,
      })
      .first(),
  ).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/fenster-toast-de.png` });
  // The toast times out; the notice stays in the footer.
  await page.evaluate((n) => {
    (window as any).__emit("notices-changed", { notices: [n], raised: null });
  }, NOTICE);
  const text = page
    .locator("div[data-notices]")
    .getByText("Die App hat den Text nicht rechtzeitig", {
      exact: false,
    });
  await expect(text).toBeHidden({ timeout: 15000 });
  // The menu bar's notice line opens the window with the list (lib.rs).
  await page.evaluate(() => (window as any).__emit("show-notices", null));
  await expect(text.first()).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/fenster-liste-de.png` });
});

test("Was geteilt wird lists the computer figures", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "settings" });
  await page.waitForTimeout(400);
  await page.getByRole("button", { name: "Was geteilt wird" }).first().click();
  await expect(page.getByText(/Dein Computer/)).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/was-geteilt-wird-de.png` });
});
