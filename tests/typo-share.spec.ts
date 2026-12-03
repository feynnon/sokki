// "Share my typos" in Settings › Sharing: the switch and its sheet. Made-up data
// (tests/fake-app.ts).
import { expect, test } from "@playwright/test";
import { open } from "./fake-app";

test.use({ viewport: { width: 1120, height: 720 } });

test("Settings shows Share my typos and what is shared", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "settings" });
  await expect(
    page.getByText("Meine Tippfehler teilen", { exact: true }),
  ).toBeVisible();
  await page.screenshot({ path: "test-results/typo-share/settings-de.png" });
  await page.getByRole("button", { name: "Was geteilt wird" }).last().click();
  await expect(page.getByText(/„nciht“ → „nicht“/)).toBeVisible();
  await page.screenshot({ path: "test-results/typo-share/sheet-de.png" });
});
