import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * Workflows (card workflows-page, design E2, Robin 2026-12-02): the
 * overview of everything Sokki does by itself, built-in steps and own hooks
 * with switches, the default "Aufgaben abarbeiten lassen", what waits for
 * approval, and "Neuer Workflow" by chat in the panel on the right. Fake
 * app, invented meetings and hooks (`workflows_view` in fake-app.ts).
 *
 * The pictures go to test-results/workflows/ (docs/canvas-boards.json).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/workflows";
const de: Scenario = { lang: "de", theme: "dark", section: "workflows" };

async function shot(page: Page, name: string) {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const calls = (page: Page) =>
  page.evaluate(() => (window as any).__args as [string, any][]);

test("the overview shows built-in steps, the default and own hooks", async ({
  page,
}) => {
  await open(page, de);
  await expect(page.getByRole("button", { name: "Workflows" })).toHaveAttribute(
    "aria-current",
    "page",
  );
  await expect(page.getByRole("heading", { name: "Workflows" })).toBeVisible();
  for (const id of ["mail_notes", "tasks", "notes-to-git", "approve"])
    await expect(page.locator(`[data-workflow='${id}']`)).toBeVisible();
  await expect(page.locator("[data-workflow='tasks']")).toContainText(
    "Aufgaben abarbeiten lassen",
  );
  await expect(page.locator("[data-workflow='tasks']")).toContainText(
    "Notiz geht an Anthropic",
  );
  await expect(page.getByText("Beim Start eines Meetings")).toBeVisible();
  await expect(page.locator("[data-workflow='slack-status-on']")).toBeVisible();
  await expect(page.getByText("Zu festen Zeiten")).toBeVisible();
  await expect(page.locator("[data-workflow='weekly-retro']")).toContainText(
    "0 17 * * fri",
  );
  await expect(page.locator("[data-workflow='approve']")).toContainText(
    "Angebotsanfrage an Druckerei Kranich",
  );
  await shot(page, "uebersicht");
});

test("switches change the same setting as Settings, and hooks.toml", async ({
  page,
}) => {
  await open(page, de);
  await page
    .getByRole("checkbox", { name: "An alle mailen" })
    .click({ force: true });
  await expect
    .poll(async () =>
      (await calls(page)).some(
        ([c, a]) =>
          c === "set_meeting_settings" &&
          a.settings.mail_notes_auto === false &&
          a.settings.mail_notes_auto_set === true,
      ),
    )
    .toBe(true);
  await page
    .getByRole("checkbox", { name: "notes-to-git" })
    .click({ force: true });
  await expect
    .poll(async () =>
      (await calls(page)).some(
        ([c, a]) =>
          c === "workflows_set_hook" &&
          a.name === "notes-to-git" &&
          a.on === false,
      ),
    )
    .toBe(true);
  await page
    .getByRole("checkbox", { name: "Aufgaben abarbeiten lassen" })
    .click({ force: true });
  await expect
    .poll(async () =>
      (await calls(page)).some(
        ([c, a]) =>
          c === "workflows_set_tasks" && a.on === false && a.agent === "claude",
      ),
    )
    .toBe(true);
});

test("a new workflow: described, built, shown as a draft, switched on", async ({
  page,
}) => {
  await open(page, de);
  await page.getByTestId("workflows-new").click();
  const panel = page.getByTestId("workflows-panel");
  await expect(panel).toContainText("Was soll Sokki von selbst tun?");
  await shot(page, "neu");
  await page
    .getByTestId("workflows-input")
    .fill(
      "Nach jedem Meeting meine offenen Aufgaben in eine CSV-Datei schreiben",
    );
  await page.getByTestId("workflows-input").press("Enter");
  await expect(panel).toContainText("baut und testet");
  const card = panel.getByTestId("workflow-card");
  await expect(card).toContainText("Offene Aufgaben in eine CSV");
  await expect(card).toContainText("niemanden, bleibt auf dem Mac");
  // The new hook stands in the flow as a draft until it is switched on.
  const row = page.locator("[data-workflow='aufgaben-csv']");
  await expect(row).toContainText("Entwurf");
  await shot(page, "neu-ergebnis");
  await card.getByRole("button", { name: "Einschalten" }).click();
  await expect(card).toContainText("An");
  await expect(row).toContainText("eigener Hook");
  const sent = await page.evaluate(() => (window as any).__wfChat);
  expect(sent).toEqual([
    {
      role: "user",
      text: "Nach jedem Meeting meine offenen Aufgaben in eine CSV-Datei schreiben",
    },
  ]);
});

test("what the agent prepared: review, send, drop", async ({ page }) => {
  await open(page, de);
  await page
    .locator("[data-workflow='approve']")
    .getByRole("button", { name: "Ansehen" })
    .click();
  const panel = page.getByTestId("workflows-panel");
  const items = panel.getByTestId("waiting-item");
  await expect(items).toHaveCount(2);
  await expect(items.first()).toContainText(
    "angebote@druckerei-kranich.example",
  );
  await expect(panel).toContainText("Erst dein Klick sendet");
  await shot(page, "freigabe");
  await items.first().getByRole("button", { name: "Senden" }).click();
  await expect(items).toHaveCount(1);
  await items.first().getByRole("button", { name: "Öffnen" }).click();
  await items.first().getByRole("button", { name: "Verwerfen" }).click();
  await expect(panel).toBeHidden();
  const acts = await page.evaluate(() => (window as any).__wfActions);
  expect(acts).toEqual(["send:1", "open:2", "drop:2"]);
});

test("the skill goes to the person's AI tools in one click", async ({
  page,
}) => {
  await open(page, de);
  await page.getByTestId("workflows-skill").click();
  await expect(page.getByText("Skill installiert")).toBeVisible();
});
