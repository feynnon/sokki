import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * Aufgaben (design 1 "Liste + Erledigen lassen", standard A, Robin
 * 2026-12-10; round two V1 "Ruhige Zeile + Neu anfangen", 14.12.): every
 * task from every meeting in the sidebar, one quiet line each, time and
 * quote on hover, ticked off in the note, "Neu anfangen" for a clean slate,
 * one task handed to an agent (and so done), a switch that takes the page
 * out of the sidebar. Fake app, invented meetings (`tasks_list` in
 * fake-app.ts).
 *
 * The pictures go to test-results/tasks/ (docs/canvas-boards.json).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/tasks";
const de: Scenario = { lang: "de", theme: "dark", section: "tasks" };

async function shot(page: Page, name: string) {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const counted = (page: Page) =>
  page.evaluate(() => ((window as any).__tasksCounts ?? []) as string[]);
const meetingSettings = (page: Page) =>
  page.evaluate(
    () =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === "set_meeting_settings")
        .map(([, a]) => a.settings) as any[],
  );

test("Aufgaben: one quiet line per task, time and quote on hover", async ({
  page,
}) => {
  await open(page, de);
  await expect(page.getByRole("button", { name: "Aufgaben" })).toHaveAttribute(
    "aria-current",
    "page",
  );
  const rows = page.getByTestId("task-row");
  // Open: six of seven; the ticked one only under "Erledigt".
  await expect(rows).toHaveCount(6);
  await expect(page.getByTestId("tasks-group")).toHaveCount(3);
  // Within a meeting by person, yours first (Robin, 16.12.); the fake
  // note lists the other person's task first.
  await expect(
    page
      .getByTestId("tasks-group")
      .filter({ hasText: "Lieferanten-Call" })
      .getByTestId("task-row"),
  ).toContainText(["Muster der neuen Kartons", "Preise für 2027"]);
  const first = rows.first();
  await expect(first).toContainText(
    "Checkout-Formular auf dem Handy durchtesten",
  );
  await expect(first).toContainText("Ich");
  await expect(first).toContainText("bis Freitag");
  // Quiet until you point at it.
  await expect(first.getByTestId("task-jump")).toBeHidden();
  await expect(first.getByTestId("task-quote")).toBeHidden();
  await page.mouse.move(10, 790);
  await shot(page, "liste");
  await first.hover();
  await expect(first.getByTestId("task-jump")).toHaveText("12:04 ›");
  await expect(first.getByTestId("task-quote")).toBeVisible();
  await expect(first.getByTestId("task-quote")).toContainText(
    "Formular auf dem Handy",
  );
  await shot(page, "zeigen");
  expect(await counted(page)).toContain("opened");
  // One click into the transcript.
  await first.getByTestId("task-jump").click();
  await expect(page.getByRole("button", { name: "Meetings" })).toHaveAttribute(
    "aria-current",
    "page",
  );
});

test("done filter and the standard for new tasks, without the footnote", async ({
  page,
}) => {
  await open(page, de);
  const rows = page.getByTestId("task-row");
  await page.getByTestId("tasks-filter-done").click();
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText("Plakatentwurf");
  await page.getByTestId("tasks-filter-open").click();
  const standard = page.getByTestId("tasks-standard");
  // The fake has it on with Claude Code; back to nothing.
  await expect(standard).toHaveText("Mit Claude Code vorbereiten");
  await standard.click();
  const menu = page.getByRole("menu");
  await expect(menu).toContainText("Was soll mit neuen Aufgaben passieren?");
  await expect(menu).not.toContainText("Derselbe Schalter");
  await expect(page.getByTestId("tasks-standard-codex")).toBeDisabled();
  await page.getByTestId("tasks-standard-none").click();
  await expect(standard).toHaveText("Nichts tun");
  expect(await page.evaluate(() => (window as any).__wf.tasks.on)).toBe(false);
  expect(await counted(page)).toContain("new_nothing");
  await standard.click();
  await shot(page, "standard");
});

test("tick off: at once, into the note", async ({ page }) => {
  await open(page, de);
  const row = page
    .getByTestId("task-row")
    .filter({ hasText: "PR für das neue Checkout" });
  await row.getByRole("checkbox").check();
  // It stays, struck through, so a slip can be undone.
  await expect(row.getByRole("checkbox")).toBeChecked();
  await row.getByRole("checkbox").uncheck();
  await expect(row.getByRole("checkbox")).not.toBeChecked();
  const ticks = await page.evaluate(() => (window as any).__taskTicks);
  expect(ticks).toEqual([
    "x:PR für das neue Checkout fertig machen",
    "-:PR für das neue Checkout fertig machen",
  ]);
});

test("Neu anfangen: older open tasks leave Offen at once, nothing written", async ({
  page,
}) => {
  await open(page, de);
  const rows = page.getByTestId("task-row");
  await expect(page.getByTestId("tasks-filter-open")).toContainText("6");
  await page.getByTestId("tasks-clean-slate").click();
  // Only what an agent prepared and waits for you stays.
  await expect(rows).toHaveCount(2);
  await expect(page.getByTestId("tasks-filter-open")).toContainText("2");
  await expect(page.getByTestId("tasks-hidden")).toContainText(
    "4 Aufgaben von vor dem",
  );
  await page.mouse.move(10, 790);
  await shot(page, "neu-anfangen");
  const saved = (await meetingSettings(page)).at(-1);
  expect(saved.tasks_since).toBeGreaterThan(1_700_000_000);
  expect(await page.evaluate(() => (window as any).__taskTicks)).toBeFalsy();
  expect(await counted(page)).toContain("clean_slate");
  // Everything is still under "Alle".
  await page.getByTestId("tasks-filter-all").click();
  await expect(rows).toHaveCount(7);
  await page.getByTestId("tasks-filter-open").click();
  await page.getByTestId("tasks-show-again").click();
  await expect(rows).toHaveCount(6);
  expect((await meetingSettings(page)).at(-1).tasks_since).toBe(0);
});

test("get it done: handed over counts as done, what it prepared waits at the task", async ({
  page,
}) => {
  await open(page, de);
  await page.evaluate(() => ((window as any).__handOffMs = 1500));
  const row = page
    .getByTestId("task-row")
    .filter({ hasText: "Checkout-Formular" });
  await row.hover();
  await shot(page, "erledigen-lassen");
  await row.getByTestId("task-hand-off").click();
  // Ticked at once; it stays in view while the agent works.
  await expect(row.getByRole("checkbox")).toBeChecked();
  await expect(row.getByTestId("task-running")).toContainText(
    "Claude Code ist dran",
  );
  await expect(row.getByTestId("waiting-item")).toContainText(
    "Testbericht an Alex",
    { timeout: 5000 },
  );
  expect(
    await page.evaluate(() =>
      (window as any).__tasks.find((t: any) =>
        t.text.startsWith("Checkout-Formular"),
      ),
    ),
  ).toMatchObject({ done: true });
  // What waited before sits at its own task.
  const herbst = page
    .getByTestId("task-row")
    .filter({ hasText: "Angebot für 500 Plakate" });
  await expect(herbst.getByTestId("waiting-item")).toContainText(
    "angebote@druckerei-kranich.example",
  );
  await page.mouse.move(10, 790);
  await shot(page, "vorbereitet");
  await herbst.getByRole("button", { name: "Senden" }).click();
  await expect(herbst.getByTestId("waiting-item")).toHaveCount(0);
  const acts = await page.evaluate(() => (window as any).__wfActions);
  expect(acts).toEqual(["send:1"]);
  const handed = await page.evaluate(() => (window as any).__handOffs);
  expect(handed).toEqual([
    "claude:Checkout-Formular auf dem Handy durchtesten",
  ]);
});

test("what the agent prepared continues once per meeting, in the person's own agent app", async ({
  page,
}) => {
  // Robin 2026-12-14: "Wir sind nur das Gateway": no review in Sokki when
  // the run kept its session. Robin 17.12.2026, 4A: one agent session works
  // through all of a meeting's tasks, so "Weiter in" is the meeting's; each
  // task only says "vorbereitet".
  await page.addInitScript(() => ((window as any).__continueIn = "Claude"));
  await open(page, de);
  const herbst = page
    .getByTestId("tasks-group")
    .filter({ hasText: "Herbstaktion planen" });
  await expect(herbst.getByTestId("tasks-group-prepared")).toHaveText(
    // The mail keeps its own card with Senden, so it isn't counted here.
    "Claude Code hat 1 vorbereitet",
  );
  const rows = herbst.getByTestId("task-row");
  await expect(
    rows
      .filter({ hasText: "Budget-Übersicht für Lena" })
      .getByTestId("prepared-mark"),
  ).toHaveText("vorbereitet");
  // A mail with a recipient keeps its card: Sokki sends it, the agent's
  // session can't (second review 17.12.2026).
  const angebot = rows.filter({ hasText: "Angebot für 500 Plakate" });
  await expect(angebot.getByTestId("prepared-mark")).toHaveCount(0);
  await expect(herbst.getByTestId("waiting-item")).toHaveCount(1);
  await expect(angebot.getByRole("button", { name: "Senden" })).toBeVisible();
  // One button per meeting, none at the tasks, none at a meeting without.
  await expect(
    page.getByRole("button", { name: /^Weiter in Claude/ }),
  ).toHaveCount(1);
  const web = page
    .getByTestId("tasks-group")
    .filter({ hasText: "Wochenplanung Web-Team" });
  await expect(web.getByTestId("tasks-group-prepared")).toHaveCount(0);
  await page.mouse.move(10, 790);
  await shot(page, "weiter-in-claude");
  await herbst.getByRole("button", { name: /^Weiter in Claude/ }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        ((window as any).__args as [string, any][]).some(
          ([c, a]) => c === "workflows_continue" && a.meetingId === "m-herbst",
        ),
      ),
    )
    .toBe(true);
});

test("work prepared in a session can be settled here: Erledigt at the task, Senden on the mail", async ({
  page,
}) => {
  // Second review 17.12.2026: without these the items waited for good,
  // and the meeting kept its "Weiter in" and its place under "Offen".
  await page.addInitScript(() => ((window as any).__continueIn = "Claude"));
  await open(page, de);
  const herbst = page
    .getByTestId("tasks-group")
    .filter({ hasText: "Herbstaktion planen" });
  const actions = () =>
    page.evaluate(() => ((window as any).__wfActions ?? []) as string[]);
  const budget = herbst
    .getByTestId("task-row")
    .filter({ hasText: "Budget-Übersicht für Lena" });
  await budget.hover();
  await budget.getByTestId("prepared-done").click();
  await expect.poll(actions).toEqual(["done:2"]);
  await expect(budget.getByTestId("prepared-mark")).toHaveCount(0);
  await herbst.getByRole("button", { name: "Senden" }).click();
  await expect.poll(actions).toEqual(["done:2", "send:1"]);
  await expect(page.getByRole("button", { name: /^Weiter in/ })).toHaveCount(0);
});

test("ticking a task settles what was prepared for it in a session; Verwerfen at the task", async ({
  page,
}) => {
  await page.addInitScript(() => ((window as any).__continueIn = "Claude"));
  await open(page, de);
  const herbst = page
    .getByTestId("tasks-group")
    .filter({ hasText: "Herbstaktion planen" });
  const actions = () =>
    page.evaluate(() => ((window as any).__wfActions ?? []) as string[]);
  const budget = herbst
    .getByTestId("task-row")
    .filter({ hasText: "Budget-Übersicht für Lena" });
  await budget.getByRole("checkbox").check();
  await expect.poll(actions).toEqual(["done:2"]);
  await expect(budget.getByTestId("prepared-mark")).toHaveCount(0);
  // Verwerfen at a task, on hover: the fake's Budget is gone, so on the
  // mail's card.
  await herbst
    .getByTestId("waiting-item")
    .getByRole("button", { name: "Verwerfen" })
    .click();
  await expect.poll(actions).toEqual(["done:2", "drop:1"]);
});

test("a meeting with only waiting work keeps the filter and the date order", async ({
  page,
}) => {
  await page.addInitScript(() => ((window as any).__continueIn = "Claude"));
  await open(page, de);
  const titles = () =>
    page
      .getByTestId("tasks-group")
      .evaluateAll((gs) =>
        gs.map((g) => g.getAttribute("data-meeting-date") ?? ""),
      );
  // The page loads its lists after the first paint.
  await expect.poll(async () => (await titles()).length).toBeGreaterThan(1);
  const dates = await titles();
  const times = dates.map((d) => Date.parse(d));
  expect([...times].sort((a, b) => b - a)).toEqual(times);
  // "Erledigt": waiting isn't done, so no heading for it there.
  await page.getByTestId("tasks-filter-done").click();
  const herbst = page
    .getByTestId("tasks-group")
    .filter({ hasText: "Herbstaktion planen" });
  if ((await herbst.count()) > 0)
    await expect(herbst.getByTestId("task-row")).not.toHaveCount(0);
});

test("prepared work for a task the list doesn't show: at its meeting, and Erledigt is never blank", async ({
  page,
}) => {
  // No tasks at all: both prepared items are strays.
  await page.addInitScript(
    () => ((window as Window & { __tasks?: unknown[] }).__tasks = []),
  );
  await open(page, de);
  const herbst = page
    .getByTestId("tasks-group")
    .filter({ hasText: "Herbstaktion planen" });
  await expect(herbst).toHaveCount(1);
  await expect(page.getByTestId("tasks-empty")).toHaveCount(0);
  // "Erledigt": nothing done, so it says so instead of a blank page.
  await page.getByTestId("tasks-filter-done").click();
  await expect(page.getByTestId("tasks-group")).toHaveCount(0);
  await expect(page.getByTestId("tasks-empty")).toBeVisible();
});

test("the switch on top takes Aufgaben out of the sidebar; Settings brings it back", async ({
  page,
}) => {
  await open(page, de);
  const nav = page.getByRole("navigation", { name: "Sections" });
  await expect(nav.getByRole("button", { name: "Aufgaben" })).toBeVisible();
  await page
    .getByTestId("tasks-page-switch")
    .getByRole("checkbox")
    .click({ force: true });
  await expect(nav.getByRole("button", { name: "Aufgaben" })).toHaveCount(0);
  await expect(nav.getByRole("button", { name: "Meetings" })).toHaveAttribute(
    "aria-current",
    "page",
  );
  await expect(page.getByText("Aufgaben ausgeblendet").first()).toBeVisible();
  // Meanwhile another meeting setting changes (Einstellungen, `sokki
  // config`): the notice's button must not write it back (second review).
  await page.evaluate(async () => {
    const w = window as any;
    const cur = await w.__TAURI_INTERNALS__.invoke("get_app_settings", {});
    await w.__TAURI_INTERNALS__.invoke("set_meeting_settings", {
      settings: { ...cur.meetings, user_name: "Neuer Name" },
    });
  });
  // One click back, right in the notice (docs/design/fix-in-place.md).
  await page.getByRole("button", { name: "Wieder einblenden" }).first().click();
  await expect(nav.getByRole("button", { name: "Aufgaben" })).toBeVisible();
  expect((await meetingSettings(page)).at(-1)).toMatchObject({
    tasks_page: true,
    user_name: "Neuer Name",
  });
  await page
    .getByTestId("tasks-page-switch")
    .getByRole("checkbox")
    .click({ force: true });
  await expect(nav.getByRole("button", { name: "Aufgaben" })).toHaveCount(0);
  expect((await meetingSettings(page)).at(-1).tasks_page).toBe(false);
  expect(await counted(page)).toContain("turned_off");
  await nav.getByRole("button", { name: "Einstellungen" }).click();
  await page
    .getByRole("checkbox", { name: "Aufgaben-Seite" })
    .click({ force: true });
  await expect(nav.getByRole("button", { name: "Aufgaben" })).toBeVisible();
});

test("Neu anfangen keeps the tasks of a meeting still recording or processing", async ({
  page,
}) => {
  await open(page, { ...de, recording: true });
  await expect(page.getByTestId("task-row").first()).toBeVisible();
  // The running meeting's note brings a task; it started before the click.
  await page.evaluate(() => {
    const w = window as any;
    w.__tasks.push({
      meeting_id: "rec",
      meeting_title: "Läuft gerade",
      date: new Date(Date.now() - 768_000).toISOString(),
      text: "Folien bis morgen schicken",
      owner: "Ich",
      mine: true,
      done: false,
      at_ms: 60000,
      quote: "Die Folien schick ich bis morgen.",
      due_text: null,
    });
  });
  const rows = page.getByTestId("task-row");
  await expect(rows.filter({ hasText: "Folien bis morgen" })).toHaveCount(1, {
    timeout: 8000,
  });
  await page.getByTestId("tasks-clean-slate").click();
  // Two prepared ones that wait, and the running meeting's task.
  await expect(rows).toHaveCount(3);
  await expect(rows.filter({ hasText: "Folien bis morgen" })).toHaveCount(1);
});

test("a window left on Aufgaben opens Meetings once the page is switched off", async ({
  page,
}) => {
  await open(page, { ...de, meetingSettings: { tasks_page: false } });
  const nav = page.getByRole("navigation", { name: "Sections" });
  await expect(nav.getByRole("button", { name: "Aufgaben" })).toHaveCount(0);
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "meetings",
  );
});

test("Neu anfangen that can't be saved says so and shows the list as saved", async ({
  page,
}) => {
  await open(page, {
    ...de,
    extra: { set_meeting_settings: { __throw: "disk full" } },
  });
  const rows = page.getByTestId("task-row");
  await expect(rows).toHaveCount(6);
  await page.getByTestId("tasks-clean-slate").click();
  await expect(
    page.getByText("Änderung nicht gespeichert.").first(),
  ).toBeVisible();
  await expect(rows).toHaveCount(6);
});

test("turning the page off that can't be saved stays; its retry turns it off", async ({
  page,
}) => {
  await open(page, {
    ...de,
    extra: { set_meeting_settings: { __throw: "disk full" } },
  });
  await page
    .getByTestId("tasks-page-switch")
    .getByRole("checkbox")
    .click({ force: true });
  await expect(
    page.getByText("Änderung nicht gespeichert.").first(),
  ).toBeVisible();
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "tasks",
  );
  expect(await counted(page)).not.toContain("turned_off");
  // The disk is back: the notice's retry does the whole turn-off.
  await page.evaluate(() => {
    (window as any).__override = { set_meeting_settings: null };
  });
  await page.getByRole("button", { name: "Erneut versuchen" }).first().click();
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "meetings",
  );
  expect(await counted(page)).toContain("turned_off");
});
