import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * "Keep the audio" (card ask-meetings, the doctor's visit):
 * a per-meeting switch while the recording exists, gone once it is
 * deleted. Fake app, invented meetings.
 */

test("the switch keeps one meeting's recording, at once", async ({ page }) => {
  await open(page, { lang: "en", theme: "dark", section: "meetings" });
  const row = page.locator("[data-keep-audio]");
  await expect(row).toHaveAttribute("data-keep-audio", "false");
  await expect(row).toContainText("Keep the audio");
  // Says what goes and what stays (Robin 1.12.: "must be clear that this
  // is about the audio recording").
  await expect(row).toContainText(
    "Otherwise Sokki deletes it after processing. Notes, summary and transcript stay.",
  );
  await row.locator("label").click();
  await expect(row).toHaveAttribute("data-keep-audio", "true");
  await expect(row).toContainText("Kept until you delete the meeting.");
  const args = await page.evaluate(() => (window as any).__args);
  expect(args).toContainEqual([
    "set_meeting_keep_audio",
    { id: expect.any(String), keep: true },
  ]);
});

test("no switch once the recording is deleted", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    m1: { audio_deleted: true },
  });
  await expect(page.getByRole("heading").first()).toBeVisible();
  await expect(page.locator("[data-keep-audio]")).toHaveCount(0);
});
