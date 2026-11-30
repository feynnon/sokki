import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * The person's own Claude Code or Codex as the language model (Robin,
 * 30.11.2026: version A in Models › Language model, version D in setup).
 * A browser with a fake app behind it; nothing starts Sokki or a CLI.
 * Screenshots land in test-results/cli-llm/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/cli-llm";

const CLAUDE = {
  provider: "claude_cli",
  path: "/opt/homebrew/bin/claude",
  logged_in: true,
};
const CODEX = {
  provider: "codex_cli",
  path: "/opt/homebrew/bin/codex",
  logged_in: true,
};

async function languageTab(page: Page, s: Scenario) {
  await open(page, { lang: "de", theme: "dark", section: "models", ...s });
  await page.getByRole("tab", { name: "Sprachmodell" }).click();
}

const calls = (page: Page, cmd: string) =>
  page.evaluate(
    (c) => (window as any).__args.filter((x: any) => x[0] === c),
    cmd,
  );

test("found CLIs get their own group; nothing changes before the consent", async ({
  page,
}) => {
  await languageTab(page, {
    meetingSettings: { summary_enabled: true, llm_provider: "builtin" },
    extra: { find_llm_clis: [CLAUDE, CODEX] },
  });
  await expect(
    page.getByText("Mit deinem Abo · auf diesem Mac gefunden"),
  ).toBeVisible();
  await expect(page.getByText("Claude Code", { exact: true })).toBeVisible();
  await expect(page.getByText("Codex", { exact: true })).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/a-gefunden.png` });

  await page.getByText("Claude Code", { exact: true }).click();
  await expect(
    page.getByText("Deine Transkripte gehen dann an Anthropic"),
  ).toBeVisible();
  expect(await calls(page, "set_meeting_settings")).toHaveLength(0);
  await page.screenshot({ path: `${SHOTS}/a-zustimmung.png` });

  await page.getByRole("button", { name: /Claude nutzen/ }).click();
  const saved = await calls(page, "set_meeting_settings");
  expect(saved.at(-1)[1].settings).toMatchObject({
    llm_provider: "claude_cli",
    cli_model: "",
    summary_enabled: true,
  });
});

test("Esc closes the consent without switching", async ({ page }) => {
  await languageTab(page, {
    meetingSettings: { summary_enabled: true, llm_provider: "builtin" },
    extra: { find_llm_clis: [CLAUDE] },
  });
  await page.getByText("Claude Code", { exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(
    page.getByText("Deine Transkripte gehen dann an Anthropic"),
  ).toBeHidden();
  expect(await calls(page, "set_meeting_settings")).toHaveLength(0);
});

test("the selected CLI shows its model and what it writes", async ({
  page,
}) => {
  await languageTab(page, {
    meetingSettings: {
      summary_enabled: true,
      llm_provider: "claude_cli",
      cli_model: "",
    },
    extra: {
      find_llm_clis: [CLAUDE, CODEX],
      meeting_llm_status: { state: "ready", detail: "opus" },
    },
  });
  await expect(
    page.getByRole("radio", { name: "Opus · genauer" }),
  ).toHaveAttribute("aria-checked", "true");
  await expect(
    page.getByText("Bereit. Transkripte gehen an Anthropic."),
  ).toBeVisible();
  await expect(page.getByText(/Diktate bleiben auf diesem Mac/)).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/a-gewaehlt.png` });
  await page.getByRole("radio", { name: "Sonnet · schneller" }).click();
  const saved = await calls(page, "set_meeting_settings");
  expect(saved.at(-1)[1].settings).toMatchObject({
    llm_provider: "claude_cli",
    cli_model: "sonnet",
  });
});

test("signed out: the row says so and one click opens the sign-in", async ({
  page,
}) => {
  await languageTab(page, {
    meetingSettings: { summary_enabled: true, llm_provider: "claude_cli" },
    extra: {
      find_llm_clis: [{ ...CLAUDE, logged_in: false }],
      meeting_llm_status: { state: "logged_out", detail: "opus" },
    },
  });
  await expect(page.getByText("Abgemeldet", { exact: true })).toBeVisible();
  await expect(
    page.getByText(
      "Claude Code ist abgemeldet. Bis du dich anmeldest, schreibt Gemma auf diesem Mac.",
    ),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/a-abgemeldet.png` });
  await page.getByRole("button", { name: "Im Terminal anmelden" }).click();
  const opened = await calls(page, "open_cli_login");
  expect(opened.at(-1)[1]).toMatchObject({ provider: "claude_cli" });
});

test("without a CLI the page is as before", async ({ page }) => {
  await languageTab(page, {
    meetingSettings: { summary_enabled: true, llm_provider: "builtin" },
    extra: { find_llm_clis: [] },
  });
  await expect(page.getByText("Gemma 4 E4B", { exact: true })).toBeVisible();
  await expect(
    page.getByText("Mit deinem Abo · auf diesem Mac gefunden"),
  ).toBeHidden();
});
