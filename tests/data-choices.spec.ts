import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Settings › Sharing: each switch saves only itself (2026-12-03: a
 * colleague's "Share all my recordings" went off after updates, because a
 * screen saved all three choices at once). Fake app, made-up data.
 */

const choiceCalls = (page: Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][]).filter(([c]) =>
      c.startsWith("voice_data_set"),
    ),
  );

test("a switch saves only its own choice", async ({ page }) => {
  await open(page, { lang: "en", theme: "dark", section: "settings" });
  const share = page.getByRole("checkbox", { name: "Share my texts" });
  await expect(share).toBeAttached();
  await expect(share).not.toBeChecked();
  await share.locator("xpath=..").click();
  await expect(share).toBeChecked();
  await expect
    .poll(() => choiceCalls(page))
    .toEqual([["voice_data_set_choice", { choice: "texts", on: true }]]);
});

// No selling of data (Robin, 4 Dec 2026): "Share all my recordings" and
// "Ask me when there's a buyer" aren't offered; whoever has one on still
// sees it, to turn it off.
test("share-all and buyers show only while on", async ({ page }) => {
  await open(page, { lang: "en", theme: "dark", section: "settings" });
  await expect(
    page.getByRole("checkbox", { name: "Share my texts" }),
  ).toBeAttached();
  await expect(
    page.getByRole("checkbox", { name: "Share all my recordings" }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("checkbox", { name: "Ask me when there's a buyer" }),
  ).toHaveCount(0);
});

test("whoever has share-all on can turn it off", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "settings",
    extra: {
      voice_data_stats: {
        improve: true,
        errors: true,
        support: true,
        buyers: false,
        texts: false,
        dictation_audio: false,
        shared: true,
        buyer: null,
        clips: 3,
        folder: "/tmp/voice",
        total_seconds: 60,
        bytes: 1000,
        seconds_by_language: { de: 60 },
        seconds_by_source: { dictation: 60 },
        donated_clips: 3,
        donated_seconds: 60,
        typos: false,
        typos_sent: 0,
      },
    },
  });
  const share = page.getByRole("checkbox", { name: "Share all my recordings" });
  await expect(share).toBeChecked();
  await share.locator("xpath=..").click();
  await expect
    .poll(() => choiceCalls(page))
    .toEqual([["voice_data_set_choice", { choice: "support", on: false }]]);
});

test("Einstellungen › Teilen in German, for the canvas", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "settings" });
  await expect(
    page.getByRole("checkbox", { name: "Meine Texte teilen" }),
  ).toBeAttached();
  await page.waitForTimeout(400);
  await page.screenshot({
    path: `${process.env.SHOT_DIR ?? "test-results/data-choices"}/einstellungen-teilen-de.png`,
  });
});

// "Also the sound of my dictations" (Robin, 5 Dec 2026): offered in
// Settings too, so whoever said yes in setup can turn it off; saves only
// itself.
test("the sound of dictations has its own switch", async ({ page }) => {
  await open(page, { lang: "en", theme: "dark", section: "settings" });
  const sound = page.getByRole("checkbox", {
    name: "Share the sound of my dictations",
  });
  await expect(sound).not.toBeChecked();
  await sound.locator("xpath=..").click();
  await expect
    .poll(() => choiceCalls(page))
    .toEqual([
      ["voice_data_set_choice", { choice: "dictation_audio", on: true }],
    ]);
  await page.getByRole("button", { name: "What's shared" }).nth(3).click();
  await expect(
    page.getByText(/Never sound from meetings\. Sokki uses it only/),
  ).toBeVisible();
});
