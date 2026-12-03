import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * "Join us on Slack" in the sidebar (Robin, 3 Dec 2026): with a Community or
 * Patron code it opens the join link sokki.org hands out for that code; the
 * link is never in the app. Without one it opens the sponsor page. Headless,
 * with the fake app; the link here is made up. Screenshots land in
 * test-results/slack-button/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/slack-button";
const FAKE_JOIN = "https://join.slack.example/made-up";

const opened = (page: Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][])
      .filter(([cmd]) => cmd === "plugin:opener|open_url")
      .map(([, a]) => a?.url),
  );

test.describe("Join us on Slack", () => {
  test("Community code: opens Sokki's Slack", async ({ page }) => {
    await open(page, {
      lang: "en",
      theme: "dark",
      extra: { supporter_slack_url: FAKE_JOIN },
    });
    const button = page.getByTestId("join-slack");
    await expect(button).toHaveText("Join us on Slack");
    await page.screenshot({ path: `${SHOTS}/sidebar-en.png` });
    await button.click();
    await expect.poll(() => opened(page)).toEqual([FAKE_JOIN]);
  });

  test("no Community code: opens the sponsor page", async ({ page }) => {
    await open(page, {
      lang: "de",
      theme: "light",
      extra: { supporter_slack_url: { __throw: "not_community" } },
    });
    const button = page.getByTestId("join-slack");
    await expect(button).toHaveText("Slack beitreten");
    await page.screenshot({ path: `${SHOTS}/sidebar-de.png` });
    await button.click();
    await expect
      .poll(() => opened(page))
      .toEqual(["https://sokki.org/sponsor/?s=slack"]);
  });

  test("sokki.org unreachable: says so, opens nothing", async ({ page }) => {
    await open(page, {
      lang: "en",
      theme: "dark",
      extra: { supporter_slack_url: { __throw: "error sending request" } },
    });
    await page.getByTestId("join-slack").click();
    await expect(
      page.getByText("Couldn’t reach sokki.org. Try again in a moment.").last(),
    ).toBeVisible();
    expect(await opened(page)).toEqual([]);
  });
});
