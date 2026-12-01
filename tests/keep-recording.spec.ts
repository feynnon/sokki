import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Video retention (Robin, 2026-12-01):
 * - No per-meeting "Keep the audio" toggle in meeting notes.
 * - Screen video recordings default to 90 days and are settable in
 *   Settings > Meetings (and via `sokki config meetings.keep_video_days`).
 * Fake app, invented meetings.
 */

test("no per-meeting keep-audio toggle in meeting notes", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    m1: { audio_deleted: false },
  });
  await expect(page.getByRole("heading").first()).toBeVisible();
  await expect(page.locator("[data-keep-audio]")).toHaveCount(0);
  await expect(page.getByText("Keep the audio")).toHaveCount(0);
});

test("video retention defaults to 90 days and can be changed in Settings > Meetings", async ({
  page,
}) => {
  await open(page, { lang: "en", theme: "dark", section: "meetings" });
  await page.getByRole("button", { name: "Meeting settings" }).click();

  const control = page.locator("[data-keep-video-days]");
  await expect(control).toHaveAttribute("data-keep-video-days", "90");
  await expect(control).toContainText("90 days");

  // Change to 30 days.
  await control.getByRole("button").click();
  await page.getByRole("button", { name: "30 days", exact: true }).click();
  await expect(control).toHaveAttribute("data-keep-video-days", "30");

  // Change to Forever (0).
  await control.getByRole("button").click();
  await page.getByRole("button", { name: "Forever", exact: true }).click();
  await expect(control).toHaveAttribute("data-keep-video-days", "0");

  const args = await page.evaluate(() => (window as any).__args);
  const saved = args
    .filter(([cmd]: [string]) => cmd === "set_meeting_settings")
    .map(([, payload]: [string, any]) => payload.settings.keep_video_days);
  expect(saved).toEqual([30, 0]);
});

test("custom CLI video retention value displays in Settings > Meetings", async ({
  page,
}) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    meetingSettings: { keep_video_days: 45 },
  });
  await page.getByRole("button", { name: "Meeting settings" }).click();

  const control = page.locator("[data-keep-video-days]");
  await expect(control).toHaveAttribute("data-keep-video-days", "45");
  await expect(control).toContainText("45 days");
});
