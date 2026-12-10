import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * "Bildschirmaufnahme erlauben" (video::ask_for_permission,
 * ScreenPermissionDialog.tsx; Robin's pick B, 8.12.2026: Sokki comes to the
 * front with a dialog). Once at a launch while Screen Recording isn't
 * allowed, and once per meeting that wants its screen. "Erlauben" asks
 * macOS and waits; "Später" asks nothing more. Headless, with the fake
 * app. Screenshots land in test-results/screen-permission/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/screen-permission";

const openAsking = async (page: Page, lang: "de" | "en", during: boolean) => {
  await open(page, {
    lang,
    theme: "dark",
    section: "meetings",
    extra: { screen_permission_asking: during },
  });
  await page.setViewportSize({ width: 1120, height: 720 });
};

const answers = (page: Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][])
      .filter(([c]) => c === "screen_permission_answer")
      .map(([, a]) => a.answer),
  );

const TEXT = {
  de: {
    title: "Bildschirmaufnahme erlauben",
    allow: "Erlauben",
    later: "Später",
    step3: "„Beenden & erneut öffnen“",
    step3During: "„Später“ wählen, damit das Meeting weiterläuft",
  },
  en: {
    title: "Allow screen recording",
    allow: "Allow",
    later: "Later",
    step3: "“Quit & Reopen”",
    step3During: "choose “Later” so the meeting keeps going",
  },
};

for (const lang of ["de", "en"] as const) {
  for (const during of [false, true]) {
    test(`dialog: three steps, Später and Erlauben (${lang}, ${during ? "during a meeting" : "at launch"})`, async ({
      page,
    }) => {
      await openAsking(page, lang, during);
      const dialog = page.getByRole("dialog", { name: TEXT[lang].title });
      await expect(dialog).toBeVisible();
      await expect(dialog.locator("li")).toHaveCount(3);
      await expect(dialog.locator("li").nth(2)).toContainText(
        during ? TEXT[lang].step3During : TEXT[lang].step3,
      );
      await expect(
        dialog.getByRole("button", { name: TEXT[lang].allow }),
      ).toBeVisible();
      await page.screenshot({
        path: `${SHOTS}/dialog-${lang}${during ? "-during" : ""}.png`,
      });
    });
  }
}

test("Erlauben asks macOS, waits, and closes once allowed", async ({
  page,
}) => {
  await openAsking(page, "de", false);
  await page.evaluate(() => {
    (window as any).__override = { screen_permission: false };
  });
  const dialog = page.getByRole("dialog", {
    name: "Bildschirmaufnahme erlauben",
  });
  await dialog.getByRole("button", { name: "Erlauben" }).click();
  expect(await answers(page)).toEqual(["allow"]);
  await expect(dialog.getByText("Warte auf macOS …")).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/dialog-de-waiting.png` });
  await page.evaluate(() => {
    (window as any).__override = { screen_permission: true };
  });
  await expect(dialog).toHaveCount(0, { timeout: 3000 });
});

test("Sokki not in the list: after 4 s the dialog says how and shows Sokki in Finder", async ({
  page,
}) => {
  await openAsking(page, "de", false);
  await page.evaluate(() => {
    (window as any).__override = { screen_permission: false };
  });
  const dialog = page.getByRole("dialog", {
    name: "Bildschirmaufnahme erlauben",
  });
  await dialog.getByRole("button", { name: "Erlauben" }).click();
  const hint = dialog.getByTestId("screen-permission-not-listed");
  await expect(hint).toHaveCount(0);
  await expect(hint).toBeVisible({ timeout: 6000 });
  await expect(hint).toContainText("Sokki fehlt in der Liste?");
  await expect(hint).toContainText("„+“");
  await page.screenshot({ path: `${SHOTS}/dialog-de-not-listed.png` });
  await hint.getByRole("button", { name: "Sokki im Finder zeigen" }).click();
  const reveals = await page.evaluate(
    () =>
      ((window as any).__args as [string, any][]).filter(
        ([c]) => c === "screen_permission_reveal",
      ).length,
  );
  expect(reveals).toBe(1);
  // Still waiting: it closes once the switch is on.
  await page.evaluate(() => {
    (window as any).__override = { screen_permission: true };
  });
  await expect(dialog).toHaveCount(0, { timeout: 3000 });
});

test("Später and Esc close it and ask nothing more", async ({ page }) => {
  await openAsking(page, "de", false);
  const dialog = page.getByRole("dialog", {
    name: "Bildschirmaufnahme erlauben",
  });
  await dialog.getByRole("button", { name: "Später" }).click();
  await expect(dialog).toHaveCount(0);
  await openAsking(page, "de", true);
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await answers(page)).toEqual(["later"]);
});

test("nothing asked: no dialog", async ({ page }) => {
  await openAsking(page, "de", false);
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await expect(page.getByRole("dialog")).toHaveCount(0);
});
