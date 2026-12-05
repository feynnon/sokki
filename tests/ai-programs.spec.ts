import { test, expect, type Page } from "@playwright/test";
import { catalog } from "@handy-computer/models";
import { open } from "./fake-app";

/**
 * Connecting AI programs to Sokki (`sokki mcp`): setup's own step "Frag
 * deine KI nach deinen Meetings" and Settings › KI-Programme (Robin's picks,
 * 5.12.2026). A browser with a fake app behind it. Screenshots:
 * test-results/ai-programs/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/ai-programs";

const MODELS = catalog.curatedModels.map((m: any) => {
  const file = m.files[m.quant] ?? Object.values(m.files)[0];
  return {
    id: `${m.repository}/${file.filename}`,
    name: m.name,
    description: m.description,
    filename: file.filename,
    source: { HuggingFace: { repo_id: m.repository, filename: file.filename } },
    size_mb: Math.round(file.size / 1e6),
    is_downloaded: true,
    is_downloading: false,
    partial_size: 0,
    accuracy_score: 0,
    speed_score: 0,
    supports_translation: false,
    is_recommended: false,
    supported_languages: m.languages,
    supports_language_selection: false,
    is_custom: false,
    supports_streaming: !!m.capabilities?.streaming,
    supports_language_detection: false,
  };
});

type State = "off" | "connected" | "outdated" | "taken" | "unreadable";
const NAMES = {
  "claude-desktop": "Claude Desktop",
  "claude-code": "Claude Code",
  codex: "Codex",
  cursor: "Cursor",
};
/** What `ai_programs` answers: these states; `null` is not installed. */
const programs = (
  states: Record<keyof typeof NAMES, State | null>,
  reopen = false,
) => ({
  programs: Object.entries(states).map(([id, state]) => ({
    id,
    name: NAMES[id as keyof typeof NAMES],
    installed: state !== null,
    state: state ?? "off",
  })),
  reopen_claude: reopen,
});
const FRESH = programs({
  "claude-desktop": "off",
  "claude-code": "off",
  codex: "off",
  cursor: null,
});

const setup = (
  page: Page,
  step: string,
  o: { ai?: unknown; meetings?: boolean; extra?: object } = {},
) =>
  open(page, {
    lang: "de",
    theme: "dark",
    setup: {
      saved: {
        step,
        uses: {
          dictation: true,
          meetings: o.meetings ?? true,
          autocorrect: true,
          workflows: false,
        },
        systemSoundAsked: true,
      },
    },
    perms: { mic: true, acc: true, scr: false },
    extra: {
      get_available_models: MODELS,
      summary_model_setup: {
        memory_bytes: 16 * 2 ** 30,
        builtin: "ready",
        download: null,
      },
      find_llm_clis: [],
      ...(o.ai ? { ai_programs: o.ai } : {}),
      ...o.extra,
    },
  });

const sent = (page: Page, cmd = "ai_programs_set") =>
  page.evaluate(
    (cmd) =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === cmd)
        .map(([, a]) => a),
    cmd,
  );
const flip = (page: Page, name: string) =>
  page
    .locator("label", {
      has: page.getByRole("checkbox", { name, exact: true }),
    })
    .click();
const box = (page: Page, name: string) =>
  page.getByRole("checkbox", { name, exact: true });
const heading = (page: Page) =>
  page.getByRole("heading", { name: "Frag deine KI nach deinen Meetings" });
const shot = async (page: Page, name: string) => {
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
};

test.describe("setup", () => {
  test("after the models: a switch per program found, on; Connect writes them", async ({
    page,
  }) => {
    await setup(page, "model", { ai: FRESH });
    await page.getByRole("button", { name: "Weiter", exact: true }).click();
    await expect(heading(page)).toBeVisible();
    for (const name of ["Claude", "Claude Code", "Codex"])
      await expect(box(page, name)).toBeChecked();
    await expect(box(page, "Cursor")).toHaveCount(0);
    await expect(
      page.getByText("geht an Anthropic bzw. OpenAI. Sie können nur lesen."),
    ).toBeVisible();
    expect(await sent(page)).toEqual([]);
    await shot(page, "setup-ai-de");

    await flip(page, "Codex");
    await expect(
      page.getByText("Ausgeschaltet bleibt alles, wie es ist"),
    ).toBeVisible();
    await expect(page.getByText("geht an Anthropic. Sie")).toBeVisible();
    await page.getByRole("button", { name: "Verbinden", exact: true }).click();
    await expect(heading(page)).toBeHidden();
    expect(await sent(page)).toEqual([
      { ids: ["claude-desktop", "claude-code"], on: true },
    ]);
  });

  test("with the share question due: models, then Sokki besser machen?, then the AI programs", async ({
    page,
  }) => {
    await setup(page, "model", {
      ai: FRESH,
      extra: { optin_setup_due: true },
    });
    await page.getByRole("button", { name: "Weiter", exact: true }).click();
    const share = page.getByRole("heading", { name: "Sokki besser machen?" });
    await expect(share).toBeVisible();
    await page.getByRole("button", { name: "Nein danke", exact: true }).click();
    await expect(heading(page)).toBeVisible();
    await page.getByRole("button", { name: "Zurück" }).click();
    await expect(share).toBeVisible();
  });

  test("Back shows what was chosen, as written", async ({ page }) => {
    // Stateful answers: what Connect writes is what the next look finds.
    await page.addInitScript(
      (ai) => ((window as any).__ai = ai),
      JSON.parse(JSON.stringify(FRESH)),
    );
    await setup(page, "ai");
    await expect(heading(page)).toBeVisible();
    await flip(page, "Codex");
    await page.getByRole("button", { name: "Verbinden", exact: true }).click();
    await expect(heading(page)).toBeHidden();
    await page.getByRole("button", { name: "Zurück", exact: true }).click();
    await expect(box(page, "Claude Code")).toBeChecked();
    await expect(box(page, "Codex")).not.toBeChecked();
    await expect(
      page.getByRole("button", { name: "Weiter", exact: true }),
    ).toBeVisible();
  });

  test("everything switched off: Continue, and nothing is written", async ({
    page,
  }) => {
    await setup(page, "ai", { ai: FRESH });
    await expect(heading(page)).toBeVisible();
    for (const name of ["Claude", "Claude Code", "Codex"])
      await flip(page, name);
    await page.getByRole("button", { name: "Weiter", exact: true }).click();
    await expect(heading(page)).toBeHidden();
    expect(await sent(page)).toEqual([]);
  });

  test("a failure shows as a notice after setup moved on", async ({ page }) => {
    await setup(page, "ai", {
      ai: FRESH,
      extra: {
        ai_programs_set: { __throw: "Codex: its settings can't be read" },
      },
    });
    await page.getByRole("button", { name: "Verbinden", exact: true }).click();
    await expect(
      page
        .getByText("Claude Desktop, Claude Code, Codex ließ sich nicht")
        .first(),
    ).toBeVisible();
  });

  for (const [why, o] of [
    ["all connected", {}],
    ["Dictation alone", { ai: FRESH, meetings: false }],
    [
      "no program on this Mac",
      {
        ai: programs({
          "claude-desktop": null,
          "claude-code": null,
          codex: null,
          cursor: null,
        }),
      },
    ],
  ] as const) {
    test(`no step with ${why}`, async ({ page }) => {
      await setup(page, "model", o);
      await page
        .getByRole("button", { name: /^(Weiter|.*herunterladen.*)$/ })
        .first()
        .click();
      await expect(page.getByRole("heading", { level: 1 })).not.toHaveText(
        /Modelle|Modell/,
      );
      await expect(heading(page)).toHaveCount(0);
    });
  }
});

test.describe("settings", () => {
  const mixed = programs({
    "claude-desktop": "off",
    "claude-code": "connected",
    codex: "off",
    cursor: null,
  });

  test("a switch per program; turning one writes its settings", async ({
    page,
  }) => {
    // A command the fake app doesn't answer shows up as a page error.
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await open(page, { lang: "de", theme: "dark", section: "settings" });
    await page.evaluate((ai) => ((window as any).__ai = ai), mixed);
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    const group = page.locator("#ai-programs");
    await expect(group.getByText("Nicht auf diesem Mac.")).toBeVisible();
    await expect(box(page, "Cursor")).toBeDisabled();
    await expect(box(page, "Claude Code")).toBeChecked();
    await expect(box(page, "Codex")).not.toBeChecked();
    await group.scrollIntoViewIfNeeded();
    await shot(page, "settings-ai-de");

    await flip(page, "Codex");
    await expect(box(page, "Codex")).toBeChecked();
    expect(await sent(page)).toEqual([{ ids: ["codex"], on: true }]);

    // The Claude app runs since before: Sokki reopens it on a click.
    await flip(page, "Claude Desktop");
    await expect(
      group.getByText("Verbunden. Gilt, sobald Claude neu geöffnet ist."),
    ).toBeVisible();
    await shot(page, "settings-ai-reopen-de");
    await group.getByRole("button", { name: "Claude neu öffnen" }).click();
    await expect(
      group.getByRole("button", { name: "Claude neu öffnen" }),
    ).toHaveCount(0);
    expect(await sent(page, "ai_programs_reopen_claude")).toHaveLength(1);
    expect(errors).toEqual([]);
  });

  test("outdated reconnects; another server's name and a broken file stay alone", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "settings",
      extra: {
        ai_programs: programs({
          "claude-desktop": "taken",
          "claude-code": "outdated",
          codex: "unreadable",
          cursor: null,
        }),
      },
    });
    const group = page.locator("#ai-programs");
    await expect(box(page, "Claude Desktop")).toBeDisabled();
    await expect(box(page, "Codex")).toBeDisabled();
    await group.getByRole("button", { name: "Neu verbinden" }).click();
    expect(await sent(page)).toEqual([{ ids: ["claude-code"], on: true }]);
  });

  test("no sokki in this build: no group", async ({ page }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "settings",
      extra: { ai_programs: { programs: [], reopen_claude: false } },
    });
    await expect(
      page.getByRole("heading", { name: "Entwicklermodus" }),
    ).toBeVisible();
    await expect(page.locator("#ai-programs")).toHaveCount(0);
  });
});
