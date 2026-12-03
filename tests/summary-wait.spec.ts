import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * A waiting summary says what it waits for, and offers a way out
 * (first-impression, 3.12.2026: a first meeting's summary waited 30 min for
 * free memory, saying only "follows once the language model is ready").
 * Fake app, invented meeting.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/summary-wait";
const GB = 1e9;
const waiting = {
  summary_missing: "waiting",
  warnings: ["The summary follows once the language model is ready."],
};
const claude = {
  provider: "claude_cli",
  path: "/opt/homebrew/bin/claude",
  logged_in: true,
};
const args = (page: Page, cmd: string) =>
  page.evaluate(
    (cmd) =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === cmd)
        .map(([, a]) => a),
    cmd,
  );

test("waiting for memory: says how much, Try now, Write with Claude Code", async ({
  page,
}) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    m1: waiting,
    extra: {
      summary_wait: {
        reason: "memory",
        state: "",
        needed_bytes: 5.6 * GB,
        free_bytes: 2.1 * GB,
        for_s: 700,
      },
      find_llm_clis: [claude],
    },
  });
  await expect(
    page.getByText(
      "The summary waits for free memory: 5.6 GB needed, 2.1 GB free.",
    ),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Try now" })).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/memory.png` });
  await page.getByRole("button", { name: "Write with Claude Code" }).click();
  await expect
    .poll(() => args(page, "summarize_meeting_with"))
    .toEqual([{ id: expect.any(String), provider: "claude_cli" }]);
});

test("still downloading: says so; no CLI, no CLI button", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    m1: waiting,
    extra: {
      summary_wait: {
        reason: "model",
        state: "model_missing",
        needed_bytes: 0,
        free_bytes: 0,
        for_s: 30,
      },
      find_llm_clis: [],
    },
  });
  await expect(
    page.getByText("The summary follows once the notes model has downloaded."),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: /^Write with/ })).toHaveCount(
    0,
  );
});

test("the sample call plays before the notes model is in; the summary follows (Robin, 3.12.2026)", async ({
  page,
}) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    empty: true,
    extra: {
      summary_model_setup: {
        memory_bytes: 16 * 2 ** 30,
        builtin: "missing",
        download: { status: "downloading", completed: 1.9e9, total: 5.07e9 },
      },
      meeting_llm_status: { state: "model_missing", detail: "" },
    },
  });
  await expect(
    page.getByText(/The summary follows once the summary model is in · 37%/),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Play sample meeting" }),
  ).toBeEnabled();
  await page.screenshot({ path: `${SHOTS}/sample-waiting.png` });
});
