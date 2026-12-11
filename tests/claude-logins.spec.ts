import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * Two Claude subscriptions on one Mac (Robin, 11.12.2026: "Sokki can on
 * its own find the subscription that is active and is usable"). Models ›
 * Sprachmodell says which one writes; the warning comes only once every
 * one is at its limit. A browser with a fake app behind it; the addresses
 * are made up. Screenshots land in test-results/claude-logins/ (or
 * $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/claude-logins";

const CLAUDE = {
  provider: "claude_cli",
  path: "/opt/homebrew/bin/claude",
  logged_in: true,
};

/** 18:00 today on the browser's clock, and how the page writes it. */
function sixPm() {
  const six = new Date();
  six.setHours(18, 0, 0, 0);
  return {
    at: Math.floor(six.getTime() / 1000),
    time: six.toLocaleTimeString("de", { hour: "numeric", minute: "2-digit" }),
  };
}

const login = (o: Partial<Record<string, unknown>>) => ({
  dir: null,
  source: "default",
  logged_in: true,
  email: "work@example.com",
  plan: "max",
  limited_until: null,
  writing: false,
  ...o,
});

async function languageTab(page: Page, s: Partial<Scenario>) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "models",
    meetingSettings: { summary_enabled: true, llm_provider: "claude_cli" },
    ...s,
  });
  await page.getByRole("tab", { name: "Sprachmodell" }).click();
}

test("one subscription: nothing new on the page", async ({ page }) => {
  await languageTab(page, {
    extra: {
      find_llm_clis: [CLAUDE],
      meeting_llm_status: { state: "ready", detail: "sonnet" },
      claude_logins: [login({ writing: true })],
    },
  });
  await expect(
    page.getByText("Bereit. Transkripte gehen an Anthropic."),
  ).toBeVisible();
  await expect(page.locator("[data-claude-logins]")).toHaveCount(0);
});

test("the first is at its limit: the second one writes, no warning", async ({
  page,
}) => {
  const { at, time } = sixPm();
  await languageTab(page, {
    extra: {
      find_llm_clis: [CLAUDE],
      meeting_llm_status: { state: "ready", detail: "sonnet" },
      claude_logins: [
        login({ limited_until: at }),
        login({
          dir: "/Users/someone/.claude-second",
          source: "t3",
          email: "private@example.com",
          writing: true,
        }),
      ],
    },
  });
  await expect(
    page.getByText("Bereit. Transkripte gehen an Anthropic."),
  ).toBeVisible();
  await expect(page.locator("[data-claude-login]")).toHaveText([
    `work@example.com · MaxLimit bis ${time}`,
    "private@example.com · MaxSchreibt jetzt",
  ]);
  await expect(page.getByText(/Limit erreicht/)).toHaveCount(0);
  await page.screenshot({ path: `${SHOTS}/zweites-schreibt.png` });
});

test("both ready: the first writes, the second takes over at the limit", async ({
  page,
}) => {
  await languageTab(page, {
    extra: {
      find_llm_clis: [CLAUDE],
      meeting_llm_status: { state: "ready", detail: "sonnet" },
      claude_logins: [
        login({ writing: true }),
        login({
          dir: "/Users/someone/.claude-second",
          source: "t3",
          email: "private@example.com",
        }),
      ],
    },
  });
  await expect(page.locator("[data-claude-login]")).toHaveText([
    "work@example.com · MaxSchreibt jetzt",
    "private@example.com · MaxÜbernimmt beim Limit",
  ]);
  await page.screenshot({ path: `${SHOTS}/beide-bereit.png` });
});

test("all at their limit: the warning names them all, with Try now", async ({
  page,
}) => {
  const { at, time } = sixPm();
  await languageTab(page, {
    extra: {
      find_llm_clis: [CLAUDE],
      meeting_llm_status: { state: "limited", detail: String(at - 1800) },
      claude_logins: [
        login({ limited_until: at }),
        login({
          dir: "/Users/someone/.claude-second",
          source: "t3",
          email: "private@example.com",
          limited_until: at - 1800,
        }),
      ],
      retry_cli_now: true,
    },
  });
  const half = new Date((at - 1800) * 1000).toLocaleTimeString("de", {
    hour: "numeric",
    minute: "2-digit",
  });
  await expect(
    page.getByText(
      `Alle 2 Claude-Abos haben ihr Limit erreicht. Bis ${half} schreibt Gemma auf diesem Mac.`,
    ),
  ).toBeVisible();
  await expect(page.locator("[data-claude-login]")).toHaveText([
    `work@example.com · MaxLimit bis ${time}`,
    `private@example.com · MaxLimit bis ${half}`,
  ]);
  await page.screenshot({ path: `${SHOTS}/alle-am-limit.png` });
  await page.getByRole("button", { name: "Jetzt versuchen" }).click();
  const retried = await page.evaluate(
    () =>
      (window as any).__args.filter((x: any) => x[0] === "retry_cli_now")
        .length,
  );
  expect(retried).toBe(1);
});
