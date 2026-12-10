import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Settings › Daten & Teilen › Datenschutz (10 Dec 2026): a business user
 * who records client meetings sets what Sokki keeps, in plain words, and
 * each control saves only its own setting. Fake app, made-up data.
 */

const saved = (page: Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][])
      .filter(([c]) => c === "set_meeting_settings")
      .map(([, a]) => a.settings),
  );

test("the privacy group sets sound, clips, voices and video", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "settings",
    meetingSettings: { keep_audio_days: 90 },
  });
  const group = page.locator("#sokki-settings-privacy");
  await expect(group.getByText("Datenschutz", { exact: true })).toBeVisible();
  // Five rows, each in the user's words.
  for (const row of [
    "Ton der Meetings",
    "Meine Sprachschnipsel aus Meetings",
    "Nur meine Stimme merken",
    "Videos von Meetings mit Bildschirm",
    "Notizen per Mail",
  ])
    await expect(group.getByText(row, { exact: true })).toBeVisible();
  // The notes mail says plainly that clients get the whole transcript.
  await expect(group.getByText(/auch Kunden.*ganze Transkript/)).toBeVisible();
  // No technical word as a heading (docs/design/audiences.md).
  await expect(group.getByText(/embedding/i)).toHaveCount(0);

  // Sound: right after the note.
  const audio = group.locator("[data-privacy-audio]");
  await expect(audio).toHaveAttribute("data-privacy-audio", "90");
  await audio.getByRole("button").click();
  await page
    .getByRole("button", { name: "Direkt nach der Notiz", exact: true })
    .click();
  await expect(audio).toHaveAttribute("data-privacy-audio", "after");
  // The default keeps a sample of each speaker for 48 hours, and says so.
  await expect(group.getByText(/Hörprobe je Sprecher.*48 Stunden/)).toBeVisible();

  // Clips: none.
  const clips = group.locator("[data-privacy-clips]");
  await clips.getByRole("button").click();
  await page.getByRole("button", { name: "Nicht behalten" }).click();
  await expect(clips).toHaveAttribute("data-privacy-clips", "none");

  // Only my voice.
  const voice = group.getByRole("checkbox", {
    name: "Nur meine Stimme merken",
  });
  await voice.locator("xpath=..").click();
  await expect(group.locator("[data-privacy-voice]")).toHaveAttribute(
    "data-privacy-voice",
    "on",
  );

  const all = await saved(page);
  expect(all.map((s: any) => s.keep_audio_days)).toEqual([0, 0, 0]);
  expect(all.map((s: any) => s.speaker_sample_hours)).toEqual([48, 48, 48]);
  expect(all.map((s: any) => s.meeting_clips)).toEqual([
    "days30",
    "none",
    "none",
  ]);
  expect(all.map((s: any) => s.only_my_voice)).toEqual([false, false, true]);
  // The general "Aufnahmen behalten" follows: meetings' sound after the note.
  await expect(page.getByText("Ton direkt nach der Notiz")).toBeVisible();
});

test("no sound at all: right after the note without a sample", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "settings" });
  const audio = page.locator("[data-privacy-audio]");
  await expect(audio).toHaveAttribute("data-privacy-audio", "after");
  await audio.getByRole("button").click();
  await page
    .getByRole("button", { name: "Direkt nach der Notiz, ohne Hörprobe" })
    .click();
  await expect(audio).toHaveAttribute("data-privacy-audio", "nothing");
  const all = await saved(page);
  expect(all.at(-1)).toMatchObject({
    keep_audio_days: 0,
    speaker_sample_hours: 0,
  });
  // Clips: 30 days by default (Robin, 10 Dec 2026).
  await expect(page.locator("[data-privacy-clips]")).toHaveAttribute(
    "data-privacy-clips",
    "days30",
  );
});

test("Aufnahmen behalten offers 'right after the note' and leaves dictations", async ({
  page,
}) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "settings",
    meetingSettings: { keep_audio_days: 14 },
  });
  const row = page
    .locator("div")
    .filter({ hasText: /^Keep recordings/ })
    .first();
  await row.getByRole("button").first().click();
  await page.getByRole("button", { name: "Sound right after the note" }).click();
  const all = await saved(page);
  expect(all.at(-1).keep_audio_days).toBe(0);
  const dictation = await page.evaluate(() =>
    ((window as any).__args as [string, any][]).filter(
      ([c]) => c === "change_recording_retention_period_setting",
    ),
  );
  expect(dictation).toEqual([]);
});

test("Datenschutz, the group as it looks", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "settings",
    meetingSettings: { only_my_voice: true },
  });
  const group = page.locator("#sokki-settings-privacy");
  await group.scrollIntoViewIfNeeded();
  await page.waitForTimeout(300);
  await page.screenshot({ path: "test-results/privacy/Datenschutz.png" });
});
