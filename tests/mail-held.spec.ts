import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * A name Sokki only guessed (voice, call app) that no list has (guest list,
 * huddle, call) gets no notes mail by itself (Robin, 16 Dec 2026, after a
 * voice guess mailed a meeting's notes to someone who wasn't in the call;
 * his pick A of four). Invented people.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/mail-held";

const base = {
  event: "Angebot Q1",
  skipped: [{ who: "Du", why: "me" }],
  subject: "Notizen",
  body: "",
  problem: null,
  mailed: null,
  sending: false,
  in_person: false,
};

async function meeting(
  page: Page,
  preview: Record<string, unknown>,
  m1: Record<string, unknown> = {},
) {
  const at = new Date(Date.now() + 12 * 60e3);
  at.setHours(14, 47, 0, 0);
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: {
      title: "Angebot Q1",
      source_app: "Google Meet",
      speakers: ["Du", "Lea Brandt", "Jonas Weber"],
      mail_at: at.toISOString(),
      ...m1,
    },
    extra: {
      meeting_mail_preview: { ...base, ...preview },
      meeting_mail_release: null,
    },
  });
  await page
    .getByRole("button", { name: /^Angebot Q1/ })
    .first()
    .click();
  await expect(page.locator("[data-mail-held]").first()).toBeVisible();
}

const released = (page: Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][])
      .filter(([n]) => n === "meeting_mail_release")
      .map(([, a]) => a),
  );

test("a guess off the guest list waits; the invited guest's mail goes", async ({
  page,
}) => {
  await meeting(page, {
    to: [{ name: "Lea Brandt", email: "lea@example.com" }],
    held: [{ name: "Jonas Weber", email: "jonas@example.org", why: "voice" }],
    has_list: true,
    has_guest_list: true,
  });
  await expect(
    page.getByText("Notizen gehen um 14:47 an Lea Brandt"),
  ).toBeVisible();
  await expect(
    page.getByText("Ohne Jonas Weber: nur die Stimme passt, nicht eingeladen"),
  ).toBeVisible();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/vermutung-draussen.png` });
  await page.getByRole("button", { name: "Doch an Jonas" }).click();
  await expect
    .poll(() => released(page))
    .toEqual([{ id: "m1", names: ["Jonas Weber"], sendNow: false }]);
});

test("nobody sure: nothing goes by itself, one click confirms and sends", async ({
  page,
}) => {
  await meeting(page, {
    to: [],
    problem: "only_guesses",
    held: [
      { name: "Lea Brandt", email: "lea@example.com", why: "voice" },
      { name: "Jonas Weber", email: "jonas@example.org", why: "voice" },
    ],
    has_list: false,
    has_guest_list: false,
  });
  // No "Notizen gehen um … an" with nobody in it.
  await expect(page.locator("[data-mail-waiting]")).toHaveCount(0);
  await expect(
    page.getByText(
      "Keine Mail von selbst: Lea Brandt, Jonas Weber, nur die Stimme passt",
    ),
  ).toBeVisible();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/ohne-gaesteliste.png` });
  await page.getByRole("button", { name: "Stimmt, an alle senden" }).click();
  await expect
    .poll(() => released(page))
    .toEqual([
      { id: "m1", names: ["Lea Brandt", "Jonas Weber"], sendNow: true },
    ]);
});

test("no mail waiting: the click only confirms, nothing is sent", async ({
  page,
}) => {
  // While processing no mail waits yet: "Doch an Jonas" would promise a
  // send the click doesn't do (second review, 16 Dec 2026). It confirms;
  // Jonas then goes with the mail once it waits.
  await meeting(
    page,
    {
      to: [{ name: "Lea Brandt", email: "lea@example.com" }],
      held: [{ name: "Jonas Weber", email: "jonas@example.org", why: "voice" }],
      has_list: true,
      has_guest_list: true,
    },
    {
      status: { kind: "processing", stage: "summarizing", progress: null },
      note_path: null,
      mail_at: null,
    },
  );
  await expect(page.locator("[data-mail-waiting]")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Doch an Jonas" })).toHaveCount(
    0,
  );
  await page.getByRole("button", { name: "Jonas bestätigen" }).click();
  await expect
    .poll(() => released(page))
    .toEqual([{ id: "m1", names: ["Jonas Weber"], sendNow: false }]);
});

test("no held names: the line is today's", async ({ page }) => {
  const at = new Date(Date.now() + 12 * 60e3);
  at.setHours(14, 47, 0, 0);
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: { speakers: ["Du", "Lea Brandt"], mail_at: at.toISOString() },
    extra: {
      meeting_mail_preview: {
        ...base,
        to: [{ name: "Lea Brandt", email: "lea@example.com" }],
        held: [],
        has_list: true,
        has_guest_list: true,
      },
    },
  });
  await page
    .getByRole("button", { name: /^Wochenplanung Produkt/ })
    .first()
    .click();
  await expect(page.locator("[data-mail-waiting]").first()).toBeVisible();
  await expect(page.locator("[data-mail-held]")).toHaveCount(0);
});
