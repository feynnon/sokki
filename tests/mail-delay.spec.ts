import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The notes mail waits 15 minutes after the note is done (meeting/mail.rs
 * `mail_at`, Robin 3 Dec 2026), so a wrong name can be fixed first: one
 * line under the speakers (Robin's pick B). Invented people.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/mail-delay";

const preview = {
  event: "Wochenplanung Produkt",
  to: [
    { name: "Lea Brandt", email: "lea@example.com" },
    { name: "Jonas Weber", email: "jonas@example.org" },
  ],
  skipped: [{ who: "Du", why: "me" }],
  subject: "Notizen",
  body: "",
  problem: null,
  mailed: null,
  sending: false,
  in_person: false,
};

async function waiting(page: Page) {
  const at = new Date(Date.now() + 12 * 60e3);
  at.setHours(14, 47, 0, 0);
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: {
      speakers: ["Du", "Lea Brandt", "Jonas Weber"],
      mail_at: at.toISOString(),
    },
    extra: { meeting_mail_preview: preview, meeting_mail_hold: null },
  });
  const row = page
    .getByRole("button", { name: /^Wochenplanung Produkt/ })
    .first();
  await expect(row).toBeVisible();
  await row.click();
  await expect(page.locator("[data-mail-waiting]").first()).toBeVisible();
}

test("the waiting mail: one line under the speakers", async ({ page }) => {
  await waiting(page);
  await expect(
    page.getByText("Notizen gehen um 14:47 an Lea Brandt, Jonas Weber"),
  ).toBeVisible();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/wartet.png` });
});

test("Nicht senden holds the mail, Jetzt senden sends it", async ({ page }) => {
  await waiting(page);
  await page.getByRole("button", { name: "Nicht senden" }).click();
  await page.getByRole("button", { name: "Jetzt senden" }).click();
  const calls = await page.evaluate(() => (window as any).__calls as string[]);
  expect(calls).toContain("meeting_mail_hold");
  expect(calls).toContain("meeting_mail_send");
});
