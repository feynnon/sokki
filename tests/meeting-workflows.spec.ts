import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * What the person's agent prepared after a meeting, on top of its note
 * (Robin 17.12.2026, 4A: one "Weiter in Claude" per meeting, a slim bar
 * that replaced the note's "Workflows" tab). Sokki is only the gateway
 * (Robin 2026-12-14): the work continues in the person's own agent app.
 * Fake app, invented meeting and tasks.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/meeting-workflows";

const run = {
  agent: "Claude Code",
  at: "2026-12-14T10:42:00Z",
  items: [
    { title: "Angebotsanfrage an Druckerei Kranich", status: "waiting" },
    { title: "Budget-Übersicht Herbstaktion", status: "waiting" },
    { title: "Termin mit Lena verschoben", status: "done" },
  ],
  continue_in: "Claude",
};

const continued = (page: import("@playwright/test").Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][]).some(
      ([c]) => c === "workflows_continue",
    ),
  );

test("a meeting a workflow ran for has a bar on its note that continues it", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    extra: { workflows_meeting: run },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  const bar = page.locator("[data-meeting-workflows]");
  await expect(bar).toContainText("Claude Code hat 2 vorbereitet");
  // What still waits, by title.
  await expect(bar.locator("[data-run-items]")).toHaveText(
    "Angebotsanfrage an Druckerei Kranich · Budget-Übersicht Herbstaktion",
  );
  // No "Workflows" tab any more; the bar stays over every view.
  await expect(page.getByRole("tab", { name: "Workflows" })).toHaveCount(0);
  await page.getByRole("tab", { name: "Transkript" }).click();
  await expect(bar).toBeVisible();
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/leiste-de.png` });
  await bar.getByRole("button", { name: /^Weiter in Claude/ }).click();
  await expect.poll(() => continued(page)).toBe(true);
});

test("a meeting nothing ran for has no bar", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  await expect(page.getByRole("tablist", { name: "Ansichten" })).toBeVisible();
  await expect(page.locator("[data-meeting-workflows]")).toHaveCount(0);
});

test("a session that is gone says so instead of a button", async ({ page }) => {
  await open(page, {
    lang: "en",
    theme: "dark",
    section: "meetings",
    extra: { workflows_meeting: { ...run, continue_in: null } },
  });
  const bar = page.locator("[data-meeting-workflows]");
  await expect(bar.locator("[data-continue-missing]")).toHaveText(
    "This session can no longer be opened.",
  );
  await expect(bar.locator("[data-continue]")).toHaveCount(0);
});

test("with the Aufgaben page switched off, prepared work is still one click away", async ({
  page,
}) => {
  // The two tests of Workflows' review button went with it (merge
  // ef568418f); the note's bar is the way now (4A).
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    meetingSettings: { tasks_page: false },
    extra: { workflows_meeting: run },
  });
  const nav = page.getByRole("navigation", { name: "Sections" });
  await expect(nav.getByRole("button", { name: "Aufgaben" })).toHaveCount(0);
  const bar = page.locator("[data-meeting-workflows]");
  await bar.getByRole("button", { name: /^Weiter in Claude/ }).click();
  await expect.poll(() => continued(page)).toBe(true);
});
