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

test("limit reached: the row says until when, and one click tries now", async ({
  page,
}) => {
  // 18:00 today on the browser's clock, whatever the time now.
  const six = new Date();
  six.setHours(18, 0, 0, 0);
  const resetsAt = Math.floor(six.getTime() / 1000);
  const time = six.toLocaleTimeString("de", {
    hour: "numeric",
    minute: "2-digit",
  });
  await languageTab(page, {
    meetingSettings: { summary_enabled: true, llm_provider: "claude_cli" },
    extra: {
      find_llm_clis: [CLAUDE],
      meeting_llm_status: { state: "limited", detail: String(resetsAt) },
      retry_cli_now: true,
    },
  });
  const line = `Claude Code hat sein Limit erreicht. Bis ${time} schreibt Gemma auf diesem Mac.`;
  await expect(page.getByText(line)).toBeVisible();
  // The notice Sokki raised when the limit was hit, with the same time.
  await page.evaluate(([e, p]) => (window as any).__emit(e, p), [
    "notices-changed",
    {
      notices: [
        {
          code: "CliLimitReached",
          level: "warning",
          source: "model",
          detail:
            "Claude Code reached its usage limit: You've hit your session limit",
          resets_at: resetsAt,
        },
      ],
      raised: {
        code: "CliLimitReached",
        level: "warning",
        source: "model",
        detail:
          "Claude Code reached its usage limit: You've hit your session limit",
        resets_at: resetsAt,
      },
    },
  ] as const);
  // .last(): the first copy is the screen reader's live region.
  await expect(page.getByText("KI-Abo-Limit erreicht").last()).toBeVisible();
  await expect(
    page
      .getByText(
        `Das Limit deines Abos ist bis ${time} aufgebraucht. Bis dahin nutzt Sokki das Modell auf dem Mac.`,
      )
      .last(),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/a-limit.png` });
  await page.getByRole("button", { name: "Jetzt versuchen" }).click();
  expect(await calls(page, "retry_cli_now")).toHaveLength(1);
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

test("Intel Mac: no Gemma or Ollama, and nothing takes over when the CLI fails", async ({
  page,
}) => {
  await languageTab(page, {
    meetingSettings: { summary_enabled: false, llm_provider: "builtin" },
    extra: {
      find_llm_clis: [CLAUDE, CODEX],
      summary_model_setup: {
        memory_bytes: 16 * 2 ** 30,
        builtin: "unavailable",
        download: null,
      },
    },
  });
  await expect(page.getByText("Claude Code", { exact: true })).toBeVisible();
  await expect(page.getByText("Gemma 4 E4B", { exact: true })).toHaveCount(0);
  await expect(page.getByText(/via Ollama/)).toHaveCount(0);
  await page.getByText("Claude Code", { exact: true }).click();
  await expect(page.getByText(/sobald es wieder geht/)).toBeVisible();
  await expect(page.getByText(/Gemma/)).toHaveCount(0);
  await page.screenshot({ path: `${SHOTS}/intel-zustimmung.png` });
});
