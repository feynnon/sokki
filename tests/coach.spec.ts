import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * The Coach (designs A, B and D, Robin 2026-11-30): patterns with quoted
 * moments, the honest empty state, you and one person, margin notes in a
 * meeting's transcript, and "Trifft nicht zu" hiding a moment. Fake app,
 * invented meetings and people (`coachData` in fake-app.ts).
 *
 * The pictures go to test-results/coach/ (docs/canvas-boards.json).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/coach";
const de: Scenario = { lang: "de", theme: "dark", section: "coach" };

async function shot(page: Page, name: string) {
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

test("the Coach lists patterns and strengths with quoted moments", async ({
  page,
}) => {
  await open(page, de);
  const nav = page.getByRole("button", { name: "Coach" });
  await expect(nav).toHaveAttribute("aria-current", "page");
  // Patterns, then strengths, then what was seen too rarely.
  await expect(page.locator("[data-coach-pattern]")).toHaveText([
    /Du nimmst Aufgaben an dich.*4 Stellen in 3 Meetings/,
    /Meinung statt Frage.*3 Stellen in 2 Meetings/,
    /Du stellst gute Fragen.*Stärke · 3 Stellen in 3 Meetings/,
    /Du lenkst das Gespräch.*1 Stelle in 1 Meeting/,
  ]);
  await expect(page.locator("[data-coach-few]")).toContainText(
    "Noch zu wenig gesehen",
  );
  // The profile is open first (coach-profile.spec.ts); a pattern shows
  // three moments, the other way, one tip.
  await expect(page.locator("[data-coach-profile]")).toBeVisible();
  await page.locator("[data-coach-pattern='takes_task']").click();
  const detail = page.locator("[data-coach-detail='takes_task']");
  await expect(detail.getByRole("heading", { level: 2 })).toHaveText(
    "Du nimmst Aufgaben an dich",
  );
  await expect(detail.locator("[data-coach-moment]")).toHaveCount(4);
  const first = detail.locator("[data-coach-moment]").first();
  await expect(first).toContainText("1:1 mit Jonas");
  await expect(first).toContainText("Jonas: Und wer schickt die Dateien?");
  await expect(first).toContainText(
    "Du: „Mach ich, ich hab ja eh die Druckerei.“",
  );
  await expect(first.locator("[data-coach-open]")).toHaveText("12:28");
  await expect(detail).toContainText("Einmal anders");
  await expect(detail).toContainText("Willst du das übernehmen?");
  await expect(detail.locator("[data-coach-tip]")).toContainText(
    "Probier mal: Wenn jemand fragt, wer das macht",
  );
  await expect(page.locator("[data-coach-privacy]")).toHaveText(
    "Nur auf diesem Mac. Nicht für Bewertungen gedacht.",
  );
  await shot(page, "coach-muster");

  // A strength has no "Einmal anders".
  await page.locator("[data-coach-pattern='good_question']").click();
  const good = page.locator("[data-coach-detail='good_question']");
  await expect(good).toContainText("Stärke · 3 Stellen in 3 Meetings");
  await expect(good).not.toContainText("Einmal anders");

  // A moment opens its meeting at that time.
  await page.locator("[data-coach-pattern='takes_task']").click();
  await first.locator("[data-coach-open]").click();
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "meetings",
  );
});

test("“Trifft nicht zu” hides a moment for good", async ({ page }) => {
  await open(page, de);
  await page.locator("[data-coach-pattern='takes_task']").click();
  const detail = page.locator("[data-coach-detail='takes_task']");
  const moment = detail.locator("[data-coach-moment='m3@748000']");
  await expect(moment).toBeVisible();
  await moment.locator("[data-coach-feedback='wrong']").click();
  // Gone at once, without waiting for the app.
  await expect(moment).toHaveCount(0);
  const call = await page.evaluate(() =>
    (window as any).__args.find((a: any) => a[0] === "coach_feedback"),
  );
  expect(call[1]).toEqual({
    meetingId: "m3",
    atMs: 748000,
    code: "takes_task",
    feedback: "wrong",
  });
  // And after a reload of the page's data.
  await page.locator("[data-coach-pattern='steers']").click();
  await page.locator("[data-coach-pattern='takes_task']").click();
  await expect(detail.locator("[data-coach-moment='m3@748000']")).toHaveCount(
    0,
  );
  // "Trifft zu" is only remembered.
  const next = detail.locator("[data-coach-moment]").first();
  await next.locator("[data-coach-feedback='fits']").click();
  await expect(next.locator("[data-coach-feedback='fits']")).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("too little seen: an honest empty state, and older meetings to read", async ({
  page,
}) => {
  await open(page, { ...de, coach: "few" });
  await expect(page.locator("[data-coach-empty]")).toContainText(
    "Noch zu wenig gesehen",
  );
  await expect(page.locator("[data-coach-empty]")).toContainText(
    "mindestens 3-mal in 2 Meetings",
  );
  await expect(
    page.locator("[data-coach-few] [data-coach-pattern]"),
  ).toHaveCount(2);
  await expect(page.locator("[data-coach-read]")).toHaveText(
    "4 Meetings der letzten 30 Tage gelesen",
  );
  await shot(page, "coach-leer");
  await page.locator("[data-coach-backfill]").click();
  await expect(page.locator("[data-coach-backfill-progress]")).toHaveText(
    "Liest Meetings … 0 von 2",
  );
});

test("a cloud or CLI model: the privacy line names who reads", async ({
  page,
}) => {
  await open(page, { ...de, coachSendsTo: "Anthropic" });
  await expect(page.locator("[data-coach-privacy]")).toHaveText(
    "Anthropic liest die Transkripte, wie bei deinen Zusammenfassungen, auch ältere Meetings. Nicht für Bewertungen gedacht.",
  );
});

test("nothing read yet says what will happen", async ({ page }) => {
  await open(page, { ...de, coach: "none" });
  await expect(page.locator("[data-coach-empty]")).toContainText(
    "Sokki liest jedes neue Meeting, sobald die Notiz fertig ist.",
  );
});

test("you and one person: with them vs otherwise, and their own moments", async ({
  page,
}) => {
  await open(page, de);
  await page.locator("[data-coach-person='jonas']").click();
  const v = page.locator("[data-coach-person-view='jonas']");
  await expect(v.getByRole("heading", { level: 2 })).toHaveText("Du und Jonas");
  await expect(v).toContainText("3 gemeinsame Meetings");
  const pair = v.locator("[data-coach-pair='takes_task']");
  await expect(pair).toContainText("Mit Jonas: 2× in 2 Meetings");
  await expect(pair).toContainText("Sonst: 2× in 1 Meeting");
  // No score, no forecast: counts and quotes only.
  await expect(v).not.toContainText("%");
  await pair.click();
  await expect(v.locator("[data-coach-moment]").first()).toContainText(
    "Mach ich, ich hab ja eh die Druckerei.",
  );
  const theirs = v.locator("[data-coach-theirs]");
  await expect(theirs).toContainText("Was Sokki bei Jonas sah");
  await expect(theirs).toContainText("Rechtfertigung");
  await expect(theirs).toContainText("Ja, aber ich hatte ja gesagt");
  await shot(page, "coach-person");
  // Someone with nothing seen yet.
  await page.locator("[data-coach-person='lea']").click();
  await expect(page.locator("[data-coach-person-view='lea']")).toContainText(
    "In euren gemeinsamen Meetings noch nichts gesehen.",
  );
});

test("margin notes in a meeting's transcript open their pattern", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await page.getByText("Wochenplanung Produkt").first().click();
  await page.getByRole("tab", { name: /Transkript/ }).click();
  const notes = page.locator("[data-coach-note]");
  await expect(notes).toHaveText([
    "Rechtfertigung · Jonas",
    "Gespräch gelenkt",
    "Aufgabe genommen · Lea",
  ]);
  await shot(page, "coach-randnotizen");
  // A click shows the quote and the tip; "Im Coach ansehen" opens the pattern.
  const mine = page.locator("[data-coach-note='steers']");
  await mine.getByRole("button", { name: "Gespräch gelenkt" }).click();
  await expect(mine).toContainText("„Dann geht 1.4 am Donnerstag raus.“");
  await expect(mine).toContainText("Wolltest du noch etwas sagen?");
  await shot(page, "coach-randnotiz-offen");
  await mine.locator("[data-coach-show]").click();
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "coach",
  );
  await expect(page.locator("[data-coach-detail='steers']")).toBeVisible();
});

test("“Trifft nicht zu” on a margin note hides it", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await page.getByText("Wochenplanung Produkt").first().click();
  await page.getByRole("tab", { name: /Transkript/ }).click();
  const lea = page.locator("[data-coach-note='takes_task']");
  await lea.getByRole("button", { name: /Aufgabe genommen/ }).click();
  await lea.locator("[data-coach-feedback='wrong']").click();
  await expect(page.locator("[data-coach-note]")).toHaveCount(2);
});

test("the Coach in English and light", async ({ page }) => {
  await open(page, { lang: "en", theme: "light", section: "coach" });
  await expect(page.locator("[data-coach-pattern]").first()).toContainText(
    "You take tasks on yourself",
  );
  await expect(page.locator("[data-coach-privacy]")).toHaveText(
    "Only on this Mac. Not meant for judging anyone.",
  );
});
