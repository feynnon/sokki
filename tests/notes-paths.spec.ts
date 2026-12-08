import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * A meeting's notes (design A, Robin 3.12.2026, card notes-paths-styles):
 * "TL;DR" on top in its own box, and under the notes which model
 * wrote them with its score; when a signed-in Claude Code writes better,
 * "Neu mit Claude Sonnet 5.5 · 4,9/5" switches to it and writes again.
 * Beside the heading, "Neu" and "Prompt" (designs 1 and A, Robin 7.12.2026):
 * the prompt's own page with breadcrumbs, "Neu zusammenfassen" and
 * "Vorherige zurück". Fake app, invented people.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/notes-paths";

const summary =
  "## Zusammenfassung\n\n**TL;DR:** Release 1.4 kommt Donnerstag ohne Export; Lea klärt bis Mittwoch die Preise.\n\n- Release 1.4 geht am Donnerstag raus, ohne Export.\n- Lea klärt bis Mittwoch die Preise mit dem Vertrieb.\n\n## Aufgaben\n\n- [ ] **Lea**: Preise mit dem Vertrieb klären, bis Mittwoch";

const record = (
  summary_model: string | null,
  summary_redo: string | null = null,
) => ({
  id: "w1",
  started_at: new Date().toISOString(),
  duration_s: 34 * 60,
  status: { kind: "done" },
  tracks: ["mic.flac", "system.flac"],
  source_app: "Zoom",
  title: "Wochenplanung Produkt",
  note_path: "/tmp/sokki-notes/w1.md",
  speakers: ["Du", "Lea", "Jonas"],
  warnings: [],
  summary_missing: null,
  audio_deleted: false,
  online: true,
  summary_model,
  summary_redo,
});

async function notes(
  page: Page,
  summaryModel: string | null,
  claudeSignedIn: boolean,
  redo: string | null = null,
) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    meetingSettings: { summary_enabled: true, llm_provider: "builtin" },
    extra: {
      list_meetings: [record(summaryModel, redo)],
      get_meeting_note: {
        summary,
        transcript: "[00:00] Lea: Gut, dann fangen wir an.",
        combined: "",
        cites: [],
      },
      find_llm_clis: claudeSignedIn
        ? [
            {
              provider: "claude_cli",
              path: "/usr/local/bin/claude",
              logged_in: true,
            },
          ]
        : [],
    },
  });
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
}

const calls = (page: Page, cmd: string) =>
  page.evaluate(
    (c) => (window as any).__args.filter((x: any) => x[0] === c),
    cmd,
  );

test("the short version sits on top in its own box", async ({ page }) => {
  await notes(page, "builtin|gemma-4-e4b", true);
  const tldr = page.locator("[data-summary-tldr]");
  await expect(tldr).toHaveText(
    "TL;DR: Release 1.4 kommt Donnerstag ohne Export; Lea klärt bis Mittwoch die Preise.",
  );
  await expect(page.locator("[data-notes-model]")).toContainText(
    "Gemma 4 E4B · 2,4/5",
  );
  await page.screenshot({ path: `${SHOTS}/notiz-gemma.png` });
});

test("Gemma's notes offer the signed-in Claude Sonnet; one click switches and redoes", async ({
  page,
}) => {
  await notes(page, "builtin|gemma-4-e4b", true);
  const redo = page.getByRole("button", {
    name: "Neu mit Claude Sonnet 5.5 · 4,9/5",
  });
  await expect(redo).toBeVisible();
  await redo.click();
  await expect
    .poll(async () => (await calls(page, "rewrite_meeting_summary")).length)
    .toBe(1);
  expect(
    (await calls(page, "set_meeting_settings")).at(-1)[1].settings,
  ).toMatchObject({ llm_provider: "claude_cli", cli_model: "sonnet" });
});

test("nothing better signed in: only the model and its score", async ({
  page,
}) => {
  await notes(page, "builtin|gemma-4-e4b", false);
  await expect(page.locator("[data-notes-model]")).toHaveText(
    "Gemma 4 E4B · 2,4/5",
  );
  await expect(page.locator("[data-notes-model-rewrite]")).toHaveCount(0);
});

test("Sonnet's notes: no offer; older notes: no line", async ({ page }) => {
  await notes(page, "claude_cli|sonnet", true);
  await expect(page.locator("[data-notes-model]")).toHaveText(
    "Claude Sonnet 5.5 · 4,9/5",
  );
  await expect(page.locator("[data-notes-model-rewrite]")).toHaveCount(0);
  await notes(page, null, true);
  await expect(page.locator("[data-summary-tldr]")).toBeVisible();
  await expect(page.locator("[data-notes-model]")).toHaveCount(0);
});

test("“Neu” writes the summary again and says so at once", async ({ page }) => {
  await notes(page, "builtin|gemma-4-e4b", true);
  await page.locator("[data-summary-again]").click();
  await expect(page.locator("[data-summary-writing]")).toHaveText(
    "Wird neu geschrieben …",
  );
  expect(await calls(page, "rewrite_meeting_summary")).toEqual([
    ["rewrite_meeting_summary", { id: "w1" }],
  ]);
  await page.screenshot({ path: `${SHOTS}/notiz-laeuft.png` });
});

test("after a rewrite “Vorherige zurück” brings the old one back", async ({
  page,
}) => {
  await notes(page, "builtin|gemma-4-e4b", true, "done");
  await page.screenshot({ path: `${SHOTS}/notiz-vorherige.png` });
  await page.getByRole("button", { name: "Vorherige zurück" }).click();
  await expect
    .poll(async () => (await calls(page, "restore_meeting_summary")).length)
    .toBe(1);
});

test("a rewrite that failed says so and can be tried again", async ({
  page,
}) => {
  await notes(page, "builtin|gemma-4-e4b", true, "failed");
  await expect(page.locator("[data-summary-actions]")).toContainText(
    "Hat nicht geklappt",
  );
  await expect(page.locator("[data-summary-again]")).toBeVisible();
});

test("“Prompt” opens its page; copy for an LLM; new text, then back to the meeting", async ({
  page,
  context,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await notes(page, "builtin|gemma-4-e4b", true);
  await page.locator("[data-summary-prompt]").click();
  const prompt = page.locator("[data-prompt-page='summary']");
  await expect(prompt.locator("[data-crumbs]")).toHaveText(
    "Wochenplanung ProduktMeeting-Zusammenfassung",
  );
  await expect(prompt.locator("[data-prompt-text]")).toHaveValue(
    /You write meeting notes/,
  );
  // "Prompts" in Einstellungen's sidebar is lit (Leiste 1).
  await expect(
    page.locator("[data-settings-section='prompts']"),
  ).toHaveAttribute("aria-current", "page");
  await page.screenshot({ path: `${SHOTS}/prompt-seite.png` });
  await prompt.locator("[data-prompt-copy]").click();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  expect(copied).toContain("`sokki prompt get summary`");
  expect(copied).toContain("`sokki prompt set summary < DATEI`");
  expect(copied).toContain("Die Felder in {{…}} bleiben drin.");
  expect(copied).toMatch(/Mein Wunsch: $/);
  // Straight from typing to the button: the new text is saved first.
  await prompt.locator("[data-prompt-text]").fill("Nur Aufgaben.");
  await prompt.locator("[data-prompt-rewrite]").click();
  await expect(page.locator("[data-meeting-page='w1']")).toBeVisible();
  const order = await page.evaluate(() =>
    (window as any).__args
      .map((c: any) => c[0])
      .filter((c: string) =>
        ["set_meeting_settings", "rewrite_meeting_summary"].includes(c),
      ),
  );
  expect(order).toEqual(["set_meeting_settings", "rewrite_meeting_summary"]);
  expect(
    (await calls(page, "set_meeting_settings")).at(-1)[1].settings,
  ).toMatchObject({
    summary_prompt: "Nur Aufgaben.",
    summary_prompt_by: "app",
  });
});

test("the crumb leads back to the meeting without writing anything", async ({
  page,
}) => {
  await notes(page, "builtin|gemma-4-e4b", true);
  await page.locator("[data-summary-prompt]").click();
  await page
    .locator("[data-crumbs]")
    .getByRole("button", { name: "Wochenplanung Produkt" })
    .click();
  await expect(page.locator("[data-summary-tldr]")).toBeVisible();
  expect(await calls(page, "rewrite_meeting_summary")).toHaveLength(0);
});

test("from Einstellungen’s sidebar: no meeting, no rewrite button", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "settings" });
  // The prompts sit behind one entry, "Prompts" (Leiste 1, 8.12.2026).
  await page.locator("[data-settings-section='prompts']").click();
  await page.locator("[data-prompt-entry='summary']").click();
  const prompt = page.locator("[data-prompt-page='summary']");
  await expect(prompt.locator("[data-crumbs]")).toHaveText(
    "EinstellungenPromptsMeeting-Zusammenfassung",
  );
  await expect(prompt.locator("[data-prompt-rewrite]")).toHaveCount(0);
  await page.screenshot({ path: `${SHOTS}/prompt-einstellungen.png` });
  await page.locator("[data-settings-section='general']").click();
  await expect(page.locator("#settings-part-general")).toBeInViewport();
});
