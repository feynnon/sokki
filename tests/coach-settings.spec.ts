import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * Einstellungen › Coach (Coach-Weg A, Robin 2026-12-03): the gear on the
 * profile opens Einstellungen at the Coach group, which glows once; a bar
 * "Coach › Einstellungen" stays on top and leads back. The group: margin
 * notes on/off, the weekly profile on/off, the profile's model, the prompt
 * folded, with who changed it last (also `sokki coach prompt`) and Sokki's
 * prompt back. Fake app, invented text.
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

test("the prompt is folded; who changed it shows, also a Claude session", async ({
  page,
}) => {
  await open(page, byClaude);
  await viaGear(page);
  const prompt = page.locator("[data-coach-prompt='who']");
  await expect(prompt.locator("[data-coach-prompt-text]")).toHaveCount(0);
  await expect(prompt.locator("[data-coach-prompt-state]")).toHaveText(
    /^Eigener Prompt · zuletzt geändert von Claude, 3\. Dez/,
  );
  await expect(prompt).toContainText("sokki coach prompt");
  // Once the glow has come and gone.
  await expect(page.locator(".sk-arrive")).toHaveCount(1);
  await expect(page.locator(".sk-arrive")).toHaveCount(0, { timeout: 4000 });
  await prompt.locator("[data-coach-prompt-toggle]").click();
  await expect(prompt.locator("[data-coach-prompt-text]")).toHaveValue(
    /von Claude angepasst/,
  );
  await prompt.evaluate((e) => e.scrollIntoView({ block: "center" }));
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/coach-einstellungen-prompt.png` });
  // Back to Sokki's: the folded line says so, the text is Sokki's.
  await prompt.locator("[data-coach-prompt-reset]").click();
  await expect(prompt.locator("[data-coach-prompt-state]")).toHaveText(
    /^Sokkis Prompt · zuletzt geändert von dir/,
  );
  await expect(prompt.locator("[data-coach-prompt-text]")).toHaveValue(
    /Schreib wie ein guter Kollege/,
  );
  const m = await meetings(page);
  expect(m.coach_profile_prompt).toBe("");
  expect(m.coach_profile_prompt_by).toBe("app");
  await expect(prompt.locator("[data-coach-prompt-reset]")).toHaveCount(0);
});

test("editing the prompt saves it as yours; Sokki's text unchanged stays Sokki's", async ({
  page,
}) => {
  await open(page, de);
  await viaGear(page);
  const prompt = page.locator("[data-coach-prompt='who']");
  await expect(prompt.locator("[data-coach-prompt-state]")).toHaveText(
    "Sokkis Prompt",
  );
  await prompt.locator("[data-coach-prompt-toggle]").click();
  const box = prompt.locator("[data-coach-prompt-text]");
  // Unchanged: nothing is saved.
  await box.focus();
  await box.blur();
  expect((await meetings(page)).coach_profile_prompt_by ?? "").toBe("");
  await box.fill("Schreib mir drei Sätze über meine Meetings.");
  await box.blur();
  await expect(prompt.locator("[data-coach-prompt-state]")).toHaveText(
    /^Eigener Prompt · zuletzt geändert von dir/,
  );
  const m = await meetings(page);
  expect(m.coach_profile_prompt).toBe(
    "Schreib mir drei Sätze über meine Meetings.",
  );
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
  await group.getByLabel("Muster markieren").setChecked(false, { force: true });
  expect((await meetings(page)).coach_enabled).toBe(false);
});

test("“Diese Woche” has its own prompt, saved apart from “Wer du bist”", async ({
  page,
}) => {
  await open(page, de);
  await viaGear(page);
  const week = page.locator("[data-coach-prompt='week']");
  await expect(week).toContainText("Prompt · Diese Woche");
  await expect(page.locator("[data-coach-prompt='who']")).toContainText(
    "Prompt · Wer du bist",
  );
  await expect(week.locator("[data-coach-prompt-state]")).toHaveText(
    "Sokkis Prompt",
  );
  await week.locator("[data-coach-prompt-toggle]").click();
  const box = week.locator("[data-coach-prompt-text]");
  await expect(box).toHaveValue(/Arbeitswoche/);
  await expect(week).toContainText("sokki coach prompt --week");
  await box.fill("Drei Sätze über meine Woche.");
  await box.blur();
  await expect(week.locator("[data-coach-prompt-state]")).toHaveText(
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
