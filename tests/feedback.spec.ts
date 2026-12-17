import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * "Feedback" in the sidebar (design B, Robin 14.12.2026): describe, let
 * Sokki look (steps on screen, may go on in the background), see every
 * line, send. Headless, with the fake app; Rust's answers are made up here
 * (src-tauri/src/feedback.rs gathers them in the app). Screenshots land in
 * test-results/feedback/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/feedback";
const TEXT =
  "Diktate kommen in Slack seit heute früh nicht an. In Notizen geht es.";

const steps = (states: Record<string, string>, kind = "bug") =>
  (kind === "bug"
    ? [
        "device",
        "setup",
        "settings",
        "notices",
        "log",
        "activity",
        "usage",
        "report",
      ]
    : ["device", "setup", "usage"]
  ).map((key) => ({
    key,
    state: states[key] ?? "waiting",
    count:
      states[key] === "done" && key !== "report"
        ? (({ log: 6, notices: 1, settings: 19 } as Record<string, number>)[
            key
          ] ?? 5)
        : null,
    detail: key === "report" && states[key] ? "gemma-4-e4b" : null,
  }));

const PARTS = [
  {
    key: "device",
    relevant: 0,
    lines: [
      "Sokki 0.2.156",
      "macOS 26.1",
      "Model: Mac15,6",
      "Chip: Apple M3 Pro",
      "12 cores, 18 GB memory",
      "Disk: 212 of 494 GB free",
      "Speech model: parakeet-tdt-0.6b-v3",
    ],
  },
  {
    key: "setup",
    relevant: 0,
    lines: [
      "Language model: claude_cli|sonnet",
      "Runs: in the cloud",
      "Dictation cleanup: on this computer",
      "Coding CLIs found: claude_cli, codex_cli",
    ],
  },
  {
    key: "settings",
    relevant: 0,
    lines: [
      "paste_method: ctrl_v",
      "shortcut_activation: hold",
      "summary: true",
    ],
  },
  {
    key: "notices",
    relevant: 0,
    lines: ['Warning · Dictation · PasteUnconfirmed: target app "…"'],
  },
  {
    key: "log",
    relevant: 2,
    lines: [
      "[sokki::paste][WARN] paste not confirmed in com.tinyspeck.slackmacgap after 800 ms (×4)",
      "[sokki::paste][WARN] clipboard restored before target read it",
      '[sokki::audio][WARN] input device changed: "…" (×2)',
      "[sokki::update][WARN] update check failed: timeout",
    ],
  },
  {
    key: "activity",
    relevant: 0,
    lines: ["Meeting 2026-12-12 09:30 · 42 min · 3 speakers · zoom.us · done"],
  },
  {
    key: "usage",
    relevant: 0,
    lines: [
      "Using Sokki since 2026-11-03 (41 days)",
      "Meetings: 37",
      "Recorded: 29.5 hours",
      "Words dictated: 48210",
    ],
  },
];

const base = (over: Record<string, unknown>) => ({
  phase: "collecting",
  kind: "bug",
  text: TEXT,
  steps: steps({}),
  report: null,
  no_report: null,
  written_by: "",
  parts: [],
  supporter: null,
  user: null,
  given: 0,
  bounty: null,
  sent_ref: null,
  error: null,
  ...over,
});

const READY = base({
  phase: "ready",
  steps: steps({
    device: "done",
    setup: "done",
    settings: "done",
    notices: "done",
    log: "done",
    activity: "done",
    usage: "done",
    report: "done",
  }),
  report: {
    title: "Diktate landen nicht in Slack",
    summary:
      "Seit heute früh kommen Diktate in der Slack-App nicht an, in Notizen schon. Das Log meldet viermal, dass das Einfügen in Slack nicht bestätigt wurde, und dass die Zwischenablage zu früh zurückgesetzt wurde.",
    steps: [
      "Slack öffnen",
      "Diktat sprechen",
      "Nichts erscheint im Eingabefeld",
    ],
  },
  written_by: "gemma-4-e4b",
  parts: PARTS,
  supporter: { tier: "community", since: "2026-11" },
  given: 2900,
});

const override = (page: Page, o: Record<string, unknown>) =>
  page.evaluate((o) => {
    const w = window as any;
    w.__override = { ...(w.__override ?? {}), ...o };
  }, o);

const opened = (page: Page) =>
  page.evaluate(() =>
    ((window as any).__args as [string, any][])
      .filter(([cmd]) => cmd === "plugin:opener|open_url")
      .map(([, a]) => a?.url),
  );

const argsOf = (page: Page, cmd: string) =>
  page.evaluate(
    (cmd) =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === cmd)
        .map(([, a]) => a),
    cmd,
  );

test.describe("Feedback", () => {
  test("a problem: describe, Sokki looks in the background, asks, sends", async ({
    page,
  }) => {
    await open(page, { lang: "de", theme: "dark" });
    const row = page.getByTestId("feedback-open");
    await expect(row).toHaveText("Feedback");
    // Above Spenden.
    const [fb, sponsor] = await Promise.all([
      row.boundingBox(),
      page.getByRole("button", { name: "Spenden" }).boundingBox(),
    ]);
    expect(fb!.y).toBeLessThan(sponsor!.y);
    await row.click();
    await expect(page.getByRole("dialog")).toContainText("Feedback an Sokki");
    await expect(page.getByTestId("feedback-start")).toBeDisabled();
    await expect(page.getByTestId("feedback-start")).toHaveText(
      "Ticket vorbereiten",
    );
    await page.getByTestId("feedback-text").fill(TEXT);
    await page.screenshot({ path: `${SHOTS}/1-describe-de.png` });

    const looking = base({
      steps: steps({
        device: "done",
        setup: "done",
        settings: "done",
        notices: "done",
        log: "done",
        activity: "running",
      }),
    });
    await override(page, { feedback_start: looking, feedback_state: looking });
    await page.getByTestId("feedback-start").click();
    expect(await argsOf(page, "feedback_start")).toEqual([
      { kind: "bug", text: TEXT },
    ]);
    const list = page.getByTestId("feedback-steps");
    await expect(list).toContainText("schreibt daraus ein Ticket");
    await expect(list).toContainText(TEXT);
    await expect(list).toContainText("Log der letzten 24 Stunden");
    await expect(list.locator('[data-step="log"]')).toContainText("6 Zeilen");
    await expect(list.locator('[data-step="activity"]')).toHaveAttribute(
      "data-state",
      "running",
    );
    await page.screenshot({ path: `${SHOTS}/2-looking-de.png` });

    const writing = base({
      steps: steps({
        device: "done",
        setup: "done",
        settings: "done",
        notices: "done",
        log: "done",
        activity: "done",
        usage: "done",
        report: "running",
      }),
    });
    await override(page, { feedback_state: writing });
    await expect(page.getByRole("dialog")).toContainText(
      "gemma-4-e4b · auf diesem Computer",
    );
    await page.screenshot({ path: `${SHOTS}/3-writing-de.png` });

    // On in the background: the window closes, the sidebar says so.
    await page.getByTestId("feedback-background").click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(row).toHaveText("Schaut nach…");
    await page.screenshot({ path: `${SHOTS}/4-background-de.png` });

    // All together: the question opens by itself.
    await override(page, { feedback_state: READY });
    const ask = page.getByTestId("feedback-ask");
    await expect(ask).toBeVisible();
    await expect(page.getByRole("dialog")).toContainText(
      "Darf Sokki das senden?",
    );
    // The badge always goes along, and says why it matters.
    const badge = page.getByTestId("feedback-supporter");
    await expect(badge).toContainText("Sokki Community");
    await expect(badge).toContainText("wird mitgesendet");
    await expect(badge).toContainText("mehr Gewicht");
    await expect(badge.getByRole("checkbox")).toHaveCount(0);
    // A supporter sees only the badge, no hint to support.
    await expect(page.getByTestId("feedback-hint")).toHaveCount(0);
    await expect(page.getByTestId("feedback-report")).toContainText(
      "geschrieben von gemma-4-e4b",
    );
    // The lines the model named are open and marked.
    const log = ask.locator('[data-part="log"]');
    await expect(log.getByText("passt dazu")).toHaveCount(2);
    await expect(ask).toContainText(
      "Nie dabei: Transkripte, Diktate, Notizen, Meeting-Titel, Namen, Ton.",
    );
    await page.screenshot({ path: `${SHOTS}/5-ask-de.png` });
    await log.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SHOTS}/5b-ask-log-de.png` });

    // Take one log line out, leave the settings out entirely.
    await log
      .locator("li")
      .filter({ hasText: "update check failed" })
      .getByRole("button", { name: "Zeile entfernen" })
      .click();
    await ask.locator('[data-part="settings"]').getByRole("checkbox").uncheck();
    await override(page, { feedback_send: "F-7K2QX" });
    await page.getByTestId("feedback-send").click();
    await expect(page.getByRole("dialog")).toContainText("Gesendet · F-7K2QX");
    await expect(page.getByTestId("feedback-sent")).toContainText(
      "danke, dass du Sokki unterstützt",
    );
    // The bounty is offered to supporters too (Robin: "nein, immer").
    await expect(page.getByTestId("feedback-bounty")).toContainText(
      "Kopfgeld setzen?",
    );
    await page.screenshot({ path: `${SHOTS}/6-sent-de.png` });

    const [sent] = await argsOf(page, "feedback_send");
    expect(sent.text).toBe(TEXT);
    expect(Object.keys(sent).sort()).toEqual(["parts", "report", "text"]);
    expect(sent.report.title).toBe("Diktate landen nicht in Slack");
    const keys = sent.parts.map((p: any) => p.key);
    expect(keys).not.toContain("settings");
    expect(keys).toContain("usage");
    const sentLog = sent.parts.find((p: any) => p.key === "log");
    expect(sentLog.lines).toHaveLength(3);
    expect(sentLog.lines.join("\n")).not.toContain("update check failed");

    await override(page, { feedback_state: null });
    await page.getByRole("button", { name: "Nein, danke" }).click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).__calls)).toContain(
      "feedback_reset",
    );
  });

  test("a wish: no model step, usage and supporter go along", async ({
    page,
  }) => {
    await open(page, { lang: "en", theme: "dark" });
    await page.getByTestId("feedback-open").click();
    await page.getByTestId("feedback-kind-wish").click();
    await expect(page.getByTestId("feedback-start")).toHaveText(
      "Prepare ticket",
    );
    await page
      .getByTestId("feedback-text")
      .fill("A weekly digest of open tasks on Monday morning.");
    const wish = base({
      kind: "wish",
      phase: "ready",
      text: "A weekly digest of open tasks on Monday morning.",
      steps: steps({ device: "done", setup: "done", usage: "done" }, "wish"),
      parts: PARTS.filter((p) => ["device", "setup", "usage"].includes(p.key)),
      supporter: { tier: "patron", since: "2026-12" },
    });
    await override(page, { feedback_start: wish, feedback_state: wish });
    await page.getByTestId("feedback-start").click();
    const ask = page.getByTestId("feedback-ask");
    await expect(ask).toBeVisible();
    await expect(page.getByRole("dialog")).toContainText(
      "so they know who wishes for what",
    );
    await expect(page.getByTestId("feedback-report")).toHaveCount(0);
    await expect(ask).toContainText("How much you use Sokki");
    await expect(page.getByTestId("feedback-supporter")).toContainText(
      "Sokki Patron",
    );
    await expect(page.getByTestId("feedback-supporter")).toContainText(
      "the most weight",
    );
    await page.screenshot({ path: `${SHOTS}/7-wish-en.png` });
    await override(page, { feedback_send: "F-WISH2" });
    await page.getByTestId("feedback-send").click();
    await expect(page.getByRole("dialog")).toContainText("Sent · F-WISH2");
    const [sent] = await argsOf(page, "feedback_send");
    expect(sent.report).toBeNull();
  });

  test("a problem without a local model: says why; a failed send says so", async ({
    page,
  }) => {
    const cloud = base({
      phase: "ready",
      steps: steps({
        device: "done",
        setup: "done",
        settings: "done",
        notices: "done",
        log: "done",
        activity: "done",
        usage: "done",
        report: "skipped",
      }),
      no_report: "cloud",
      parts: PARTS.map((p) => ({ ...p, relevant: 0 })),
      user: { since: "2026-10", meetings: 41, hours: 6.2 },
    });
    // Gathered while the window was closed: the row says it's ready.
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: {
        feedback_state: cloud,
        feedback_send: { __throw: "error sending request" },
      },
    });
    const row = page.getByTestId("feedback-open");
    await expect(row).toHaveText("Feedback bereit");
    await row.click();
    await expect(page.getByTestId("feedback-no-report")).toContainText(
      "läuft in der Cloud",
    );
    // Not a supporter: their own badge, sent with the usage part.
    await expect(page.getByTestId("feedback-supporter")).toHaveCount(0);
    const user = page.getByTestId("feedback-user");
    await expect(user).toContainText("Nutzt Sokki seit Okt. 2026");
    await expect(user).toContainText("41 Meetings · 6,2 Std. aufgenommen");
    await expect(user).toContainText("wird mitgesendet");
    await expect(user.getByRole("button")).toHaveCount(0);
    // Design D: a soft hint under the badge, with its own button.
    const hint = page.getByTestId("feedback-hint");
    await expect(hint).toContainText(
      "Unterstütze Sokki einmalig ab 15 €, kein Abo. Ab Community (29 €) haben deine Tickets mehr Gewicht.",
    );
    await page.screenshot({ path: `${SHOTS}/8-no-report-de.png` });
    await hint.getByRole("button", { name: "Supporter werden" }).click();
    await expect
      .poll(() => opened(page))
      .toEqual(["https://sokki.org/sponsor/?s=feedback"]);
    expect(await argsOf(page, "sponsor_url")).toEqual([{ source: "feedback" }]);
    const usage = page
      .getByTestId("feedback-ask")
      .locator('[data-part="usage"]')
      .getByRole("checkbox");
    await usage.uncheck();
    await expect(user).not.toContainText("wird mitgesendet");
    await usage.check();
    await page.getByTestId("feedback-send").click();
    await expect(page.getByRole("dialog")).toContainText(
      "Senden ging nicht: error sending request",
    );
    await expect(page.getByTestId("feedback-send")).toBeEnabled();
  });

  test("a bounty after sending, with the way to Patron", async ({ page }) => {
    const ready = base({
      ...READY,
      supporter: null,
      user: { since: "2026-10", meetings: 41, hours: 6.2 },
      given: 0,
    });
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: { feedback_state: ready },
    });
    await page.getByTestId("feedback-open").click();
    await expect(page.getByTestId("feedback-hint")).toBeVisible();
    await override(page, { feedback_send: "F-7K2QX" });
    await page.getByTestId("feedback-send").click();
    const sent = { ...ready, phase: "sent", sent_ref: "F-7K2QX" };
    await override(page, { feedback_state: sent });
    const box = page.getByTestId("feedback-bounty");
    await expect(box).toContainText("Kopfgeld setzen?");
    await expect(box).toContainText(
      "Zählt zu den Supporter-Stufen: ab 15 € insgesamt bist du Supporter.",
    );
    const chips = box.getByRole("radio");
    await expect(chips).toHaveText(["2 €", "5 €", "10 €"]);
    for (const c of await chips.all())
      await expect(c).toHaveAttribute("aria-checked", "false");
    const send = page.getByTestId("feedback-bounty-send");
    await expect(send).toBeDisabled();
    await expect(
      page.getByRole("button", { name: "Nein, danke" }),
    ).toBeVisible();
    const line = box.getByTestId("feedback-bar-line");
    await expect(line).toHaveText("Noch 15 € bis Supporter");
    await expect(box.getByTestId("feedback-bar")).toContainText(
      "Supporter 15 €Community 29 €Patron 59 €",
    );
    await page.screenshot({ path: `${SHOTS}/9-bounty-de.png` });

    await chips.nth(1).click();
    await expect(chips.nth(1)).toHaveAttribute("aria-checked", "true");
    await expect(send).toHaveText("Kopfgeld senden · 5 €");
    await expect(send).toBeEnabled();
    await expect(line).toHaveText("Mit 5 €, noch 10 € bis Supporter");
    await page.screenshot({
      path: `${SHOTS}/9a-bounty-chosen-de.png`,
      animations: "disabled",
    });

    const paying = { ...sent, bounty: { euros: 5, phase: "paying" } };
    await override(page, { feedback_state: paying });
    await send.click();
    expect(await argsOf(page, "feedback_bounty_start")).toEqual([{ euros: 5 }]);
    await expect(box).toHaveAttribute("data-state", "paying");
    await expect(box).toContainText(
      "Bezahl im Browser. Sokki merkt von selbst, wenn es durch ist.",
    );
    await box.getByRole("button", { name: "Seite wieder öffnen" }).click();
    await expect
      .poll(
        async () =>
          (await page.evaluate(() => (window as any).__calls)).filter(
            (c: string) => c === "feedback_bounty_reopen",
          ).length,
      )
      .toBe(1);
    await expect(page.getByRole("button", { name: "Fertig" })).toBeVisible();
    await page.screenshot({ path: `${SHOTS}/9-bounty-paying-de.png` });

    // The store polls while paying; Rust says it went through.
    await override(page, {
      feedback_state: {
        ...sent,
        given: 500,
        bounty: { euros: 5, phase: "paid" },
      },
    });
    await expect(box).toHaveAttribute("data-state", "paid");
    await expect(box).toContainText("Danke! 5 € Kopfgeld auf F-7K2QX.");
    await expect(line).toHaveText("Noch 10 € bis Supporter");
    await page.screenshot({ path: `${SHOTS}/9b-bounty-paid-de.png` });
    await override(page, { feedback_state: null });
    await page.getByRole("button", { name: "Fertig" }).click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
  });

  test("nothing arrived: says so, may try again (English)", async ({
    page,
  }) => {
    const failed = base({
      ...READY,
      phase: "sent",
      sent_ref: "F-WISH2",
      supporter: null,
      given: 500,
      bounty: { euros: 10, phase: "failed" },
    });
    await open(page, {
      lang: "en",
      theme: "dark",
      extra: { feedback_state: failed },
    });
    await page.getByTestId("feedback-open").click();
    const box = page.getByTestId("feedback-bounty");
    await expect(box).toContainText("Put a bounty on it?");
    await expect(box).toContainText("No payment has arrived yet.");
    await expect(box.getByRole("radio")).toHaveText(["€2", "€5", "€10"]);
    await box.getByRole("radio", { name: "€10" }).click();
    await expect(page.getByTestId("feedback-bounty-send")).toHaveText(
      "Try again · €10",
    );
    await expect(box.getByTestId("feedback-bar-line")).toHaveText(
      "So far €5 · with €10 it's €15, €14 more to Community",
    );
    await page.screenshot({
      path: `${SHOTS}/9c-bounty-failed-en.png`,
      animations: "disabled",
    });
  });

  test("a Community supporter is offered it too, on the way to Patron", async ({
    page,
  }) => {
    const sent = base({
      ...READY,
      phase: "sent",
      sent_ref: "F-7K2QX",
      supporter: { tier: "community", since: "2026-11" },
      given: 2900,
    });
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: { feedback_state: sent },
    });
    await page.getByTestId("feedback-open").click();
    const box = page.getByTestId("feedback-bounty");
    const line = box.getByTestId("feedback-bar-line");
    await expect(line).toHaveText("Bisher 29 €, noch 30 € bis Patron");
    await box.getByRole("radio", { name: "10 €" }).click();
    await expect(line).toHaveText(
      "Bisher 29 € · mit 10 € sind es 39 €, noch 20 € bis Patron",
    );
    await expect(box.getByRole("meter")).toHaveAttribute("aria-valuenow", "29");
    await page.screenshot({
      path: `${SHOTS}/9d-bounty-community-de.png`,
      animations: "disabled",
    });
  });

  test("a Patron's bar is full", async ({ page }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: {
        feedback_state: base({
          ...READY,
          phase: "sent",
          sent_ref: "F-7K2QX",
          supporter: { tier: "patron", since: "2026-11" },
          given: 6400,
          bounty: { euros: 5, phase: "paid" },
        }),
      },
    });
    await page.getByTestId("feedback-open").click();
    await expect(page.getByTestId("feedback-bar-line")).toHaveText(
      "Du bist Patron. Danke!",
    );
  });

  test("Spenden asks Rust for the sponsor page, so a credit rides along", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: {
        sponsor_url:
          "https://sokki.org/sponsor/?s=sidebar#credit=sokki-abc.def&code=sokki-x.y",
      },
    });
    await page.getByRole("button", { name: "Spenden" }).click();
    await expect
      .poll(() => opened(page))
      .toEqual([
        "https://sokki.org/sponsor/?s=sidebar#credit=sokki-abc.def&code=sokki-x.y",
      ]);
    expect(await argsOf(page, "sponsor_url")).toEqual([{ source: "sidebar" }]);
  });
});
