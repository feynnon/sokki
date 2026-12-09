import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * Einstellungen › Coach (Coach-Weg A, Robin 2026-12-03): the gear on the
 * profile opens Einstellungen at the Coach group, which glows once; a bar
 * "Coach › Einstellungen" stays on top and leads back. The group: margin
 * notes on/off, the weekly profile on/off, the profile's model, and each
 * prompt's row, which opens its page under Prompts: who changed it last
 * (also `sokki prompt`), edit, Sokki's prompt back. Fake app, invented text.
 *
 * The pictures go to test-results/coach/ (docs/canvas-boards.json).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/coach";
const de: Scenario = {
  lang: "de",
  theme: "dark",
  section: "coach",
  summaryModel: "claude_cli|sonnet",
};
const CLAUDE_AT = new Date(2026, 11, 3, 9, 14).getTime();
const byClaude: Scenario = {
  ...de,
  coachPrompt: {
    text: "Du bekommst die Transkripte … (von Claude angepasst)\n\n5. Wie ich Meetings leite: wie oft ich unterbreche, wer nach mir spricht.",
    by: "Claude",
    at_ms: CLAUDE_AT,
  },
};

/** The meeting settings as the page last saved them. */
const meetings = (page: Page) =>
  page.evaluate(() => {
    const calls = ((window as any).__args ?? []) as [string, any][];
    const last = calls.filter(([c]) => c === "set_meeting_settings").pop();
    return last ? last[1].settings : {};
  });

async function viaGear(page: Page) {
  await page.locator("[data-coach-profile-settings]").click();
  await expect(page.locator("[data-settings-crumb]")).toBeVisible();
}

test("the gear opens Einstellungen at the Coach group, which glows; the bar leads back", async ({
  page,
}) => {
  await open(page, byClaude);
  const gear = page.locator("[data-coach-profile-settings]");
  await expect(gear).toHaveAttribute("aria-label", "Einstellungen fürs Profil");
  await viaGear(page);
  await expect(
    page.getByRole("heading", { level: 1, name: "Einstellungen" }),
  ).toBeAttached();
  const crumb = page.locator("[data-settings-crumb]");
  await expect(crumb).toContainText("Coach");
  await expect(crumb).toContainText("Einstellungen");
  const group = page.locator("#sokki-settings-coach");
  await expect(group.locator(".vb-card")).toHaveClass(/sk-arrive/);
  await expect(group).toBeInViewport();
  // The bar stays on top while the page scrolls under it.
  const top = await crumb.evaluate((e) => e.getBoundingClientRect().top);
  expect(top).toBeLessThan(4);
  await page.waitForTimeout(700);
  await page.screenshot({ path: `${SHOTS}/coach-einstellungen.png` });
  // The glow goes by itself.
  await expect(group.locator(".vb-card")).not.toHaveClass(/sk-arrive/, {
    timeout: 4000,
  });
  // Back to the profile.
  await crumb.getByRole("button", { name: "Zurück zum Coach" }).click();
  await expect(page.locator("[data-coach-profile]")).toBeVisible();
});

test("from the sidebar, Einstellungen has the Coach group but no bar back", async ({
  page,
}) => {
  await open(page, { ...de, section: "settings" });
  await expect(page.locator("#sokki-settings-coach")).toBeAttached();
  await expect(page.locator("[data-settings-crumb]")).toHaveCount(0);
  await expect(page.locator(".sk-arrive")).toHaveCount(0);
});

test("a prompt's row says who changed it, also a Claude session, and opens its page", async ({
  page,
}) => {
  await open(page, byClaude);
  await viaGear(page);
  const row = page.locator("[data-coach-prompt='who']");
  await expect(row.locator("[data-coach-prompt-state]")).toHaveText(
    /^Eigener Prompt · zuletzt geändert von Claude, 3\. Dez/,
  );
  await row.evaluate((e) => e.scrollIntoView({ block: "center" }));
  await page.screenshot({ path: `${SHOTS}/coach-einstellungen-prompt.png` });
  await row.click();
  const prompt = page.locator("[data-prompt-page='coach']");
  await expect(prompt.locator("[data-prompt-text]")).toHaveValue(
    /von Claude angepasst/,
  );
  await expect(prompt.locator("[data-crumbs]")).toContainText(
    "Coach: Wer du bist",
  );
  await prompt.locator("[data-prompt-reset]").click();
  await expect(prompt.locator("[data-prompt-state]")).toHaveText(
    /^Sokkis Prompt · zuletzt geändert von dir/,
  );
  await expect(prompt.locator("[data-prompt-text]")).toHaveValue(/Kurz gesagt/);
  const m = await meetings(page);
  expect(m.coach_profile_prompt).toBe("");
  expect(m.coach_profile_prompt_by).toBe("app");
  await expect(prompt.locator("[data-prompt-reset]")).toHaveCount(0);
  // The crumb leads back to the settings.
  await prompt
    .locator("[data-crumbs]")
    .getByRole("button", { name: "Einstellungen" })
    .click();
  await expect(page.locator("#sokki-settings-coach")).toBeAttached();
});

test("editing the prompt saves it as yours; Sokki's text unchanged stays Sokki's", async ({
  page,
}) => {
  await open(page, de);
  await viaGear(page);
  await page.locator("[data-coach-prompt='who']").click();
  const prompt = page.locator("[data-prompt-page='coach']");
  await expect(prompt.locator("[data-prompt-state]")).toHaveText(
    "Sokkis Prompt",
  );
  const box = prompt.locator("[data-prompt-text]");
  await expect(box).toHaveValue(/Kurz gesagt/);
  await box.focus();
  await box.blur();
  expect((await meetings(page)).coach_profile_prompt_by ?? "").toBe("");
  await box.fill("Schreib mir drei Sätze über mich.");
  await box.blur();
  await expect(prompt.locator("[data-prompt-state]")).toHaveText(
    /^Eigener Prompt · zuletzt geändert von dir/,
  );
  const m = await meetings(page);
  expect(m.coach_profile_prompt).toBe("Schreib mir drei Sätze über mich.");
  expect(m.coach_profile_prompt_by).toBe("app");
  expect(m.coach_profile_prompt_at_ms).toBeGreaterThan(0);
});

test("the pages' model and writing them on their own are set here", async ({
  page,
}) => {
  await open(page, de);
  await viaGear(page);
  const group = page.locator("#sokki-settings-coach");
  const model = group.getByRole("button", {
    name: /Wie die Zusammenfassung \(Claude Code · sonnet\)/,
  });
  await model.click();
  await page.getByText("Claude Code · sonnet", { exact: true }).click();
  expect((await meetings(page)).coach_profile_model).toBe("claude_cli|sonnet");
  await group
    .getByLabel("Seiten von selbst schreiben")
    .setChecked(false, { force: true });
  expect((await meetings(page)).coach_profile_auto).toBe(false);
  // The marks are gone (Robin, 8 Dec 2026), and their switch with them.
  await expect(group.getByLabel("Muster markieren")).toHaveCount(0);
  await expect(
    group.locator("[role=switch], input[type=checkbox]"),
  ).toHaveCount(1);
});

test("“Diese Woche” has its own prompt, saved apart from “Wer du bist”", async ({
  page,
}) => {
  await open(page, de);
  await viaGear(page);
  await expect(page.locator("[data-coach-prompt='who']")).toContainText(
    "Prompt · Wer du bist",
  );
  const row = page.locator("[data-coach-prompt='week']");
  await expect(row).toContainText("Prompt · Diese Woche");
  await row.click();
  const week = page.locator("[data-prompt-page='coach-week']");
  const box = week.locator("[data-prompt-text]");
  await expect(box).toHaveValue(/Arbeitswoche/);
  await box.fill("Drei Sätze über meine Woche.");
  await box.blur();
  await expect(week.locator("[data-prompt-state]")).toHaveText(
    /^Eigener Prompt · zuletzt geändert von dir/,
  );
  const m = await meetings(page);
  expect(m.coach_week_prompt).toBe("Drei Sätze über meine Woche.");
  expect(m.coach_week_prompt_by).toBe("app");
  expect(m.coach_profile_prompt ?? "").toBe("");
});

test("with reduced motion the group is only marked, without a pulse", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await open(page, de);
  await viaGear(page);
  const card = page.locator("#sokki-settings-coach .vb-card");
  await expect(card).toHaveClass(/sk-arrive/);
  const style = await card.evaluate((e) => {
    const c = getComputedStyle(e);
    return { name: c.animationName, shadow: c.boxShadow };
  });
  expect(style.name).toBe("none");
  expect(style.shadow).not.toBe("none");
});

test("English: the bar and the group", async ({ page }) => {
  await open(page, { ...de, lang: "en" });
  await viaGear(page);
  await expect(page.locator("[data-settings-crumb]")).toContainText("Settings");
  await expect(page.locator("#sokki-settings-coach")).toContainText(
    "Write the pages on their own",
  );
});
