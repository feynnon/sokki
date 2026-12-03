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
  const share = page.getByRole("checkbox", { name: "Share all my recordings" });
  await expect(share).toBeAttached();
  await expect(share).not.toBeChecked();
  await share.locator("xpath=..").click();
  await expect(share).toBeChecked();
  await expect
    .poll(() => choiceCalls(page))
    .toEqual([["voice_data_set_choice", { choice: "support", on: true }]]);
});
