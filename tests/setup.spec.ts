import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";
import { catalog } from "@handy-computer/models";

/**
 * The shorter setup (Robin, 3.12.2026; canvas "Einrichtung-Wofuer-A",
 * "Einrichtung-Kurz-A", "Einrichtung-Bildschirm-4"): What for (four uses,
 * all picked), Permissions, Calendar, Models, Try, Done. A browser with a
 * fake app behind it; made-up data. Screenshots: test-results/setup/ (or
 * $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/setup";
const GiB = 2 ** 30;

/** The app's model list for the curated catalog, nothing downloaded. */
const MODELS = catalog.curatedModels.map((m: any) => {
  const file = m.files[m.quant] ?? Object.values(m.files)[0];
  return {
    id: `${m.repository}/${file.filename}`,
    name: m.name,
    description: m.description,
    filename: file.filename,
    source: { HuggingFace: { repo_id: m.repository, filename: file.filename } },
    size_mb: Math.round(file.size / 1e6),
    is_downloaded: false,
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

const claude = {
  provider: "claude_cli",
  path: "/opt/homebrew/bin/claude",
  logged_in: true,
};
const all = {
  dictation: true,
  meetings: true,
  autocorrect: true,
  workflows: true,
};
const none = { mic: false, acc: false, scr: false };

const shot = async (page: Page, name: string) => {
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
};
const calls = (page: Page) =>
  page.evaluate(() => (window as any).__calls as string[]);
const args = (page: Page, cmd: string) =>
  page.evaluate(
    (cmd) =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === cmd)
        .map(([, a]) => a),
    cmd,
  );
const saved = (page: Page) =>
  page.evaluate(() =>
    JSON.parse(localStorage.getItem("sokki.onboarding") ?? "null"),
  );
const card = (page: Page, name: RegExp) =>
  page.getByRole("button", { name, pressed: undefined });

/** Setup on `step`, with these uses and CLIs, nothing allowed yet. */
/** Who writes the meeting notes now, as the (fake) backend has it. */
const notesBy = (page: Page) =>
  page.evaluate(
    async () =>
      (
        (await (
          window as unknown as {
            __TAURI_INTERNALS__: {
              invoke: (
                c: string,
              ) => Promise<{ meetings: { llm_provider: string } }>;
            };
          }
        ).__TAURI_INTERNALS__.invoke("get_app_settings")) as {
          meetings: { llm_provider: string };
        }
      ).meetings.llm_provider,
  );

const at = (
  page: Page,
  step: string,
  o: {
    lang?: "en" | "de";
    uses?: Record<string, boolean>;
    clis?: unknown[];
    memory?: number;
    /** "unavailable": an Intel Mac, no built-in model at all. */
    builtin?: string;
    extra?: Record<string, unknown>;
  } = {},
) =>
  open(page, {
    lang: o.lang ?? "de",
    theme: "dark",
    // The same computer the notes model sees: Apple Silicon unless Intel.
    machine: {
      os: "macos",
      arch: o.builtin === "unavailable" ? "x86_64" : "aarch64",
      apple_silicon: o.builtin !== "unavailable",
      chip:
        o.builtin === "unavailable" ? "Intel(R) Core(TM) i9" : "Apple M1 Pro",
      logical_cores: 10,
      memory_bytes: o.memory ?? 16 * GiB,
      gpus: [],
    },
    setup: {
      saved: {
        step,
        uses: o.uses ?? all,
        systemSoundAsked: step !== "purpose",
      },
    },
    perms: none,
    extra: {
      get_available_models: MODELS,
      summary_model_setup: {
        memory_bytes: o.memory ?? 16 * GiB,
        builtin: o.builtin ?? "missing",
        download: null,
      },
      find_llm_clis: o.clis ?? [claude],
      workflows_view: {
        tasks: { on: false, agent: "claude", last_status: null, last_at: null },
        hooks: [],
        hooks_error: null,
        hooks_file: "~/.config/sokki/hooks.toml",
        waiting: [],
        agents: [{ id: "claude", label: "Claude Code", installed: true }],
        slack_available: false,
        slack_connected: false,
        gmail: null,
      },
      ...o.extra,
    },
  });

test.describe("What for", () => {
  test("four uses, all but Workflows picked, each with what it needs", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      setup: {},
      perms: none,
      extra: { find_llm_clis: [claude] },
    });
    await expect(
      page.getByRole("heading", { name: "Wofür nutzt du Sokki?" }),
    ).toBeVisible();
    await expect(
      page.getByText("Auf Wunsch läuft alles lokal auf deinem Mac."),
    ).toBeVisible();
    for (const name of [/^Diktieren/, /^Meetings/, /^Tippfehler korrigieren/])
      await expect(card(page, name)).toHaveAttribute("aria-pressed", "true");
    // A coding CLI is an opt-in, with where the tasks go at the switch
    // (Robin, 3.12.2026, docs/strategy.md).
    await expect(card(page, /^Workflows nach Meetings/)).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    await expect(
      page.getByText("Deine Aufgaben gehen an Anthropic (Claude-Abo)"),
    ).toBeVisible();
    await shot(page, "purpose-de");
  });

  test("Workflows need Meetings: dropping Meetings drops them, picking them picks Meetings", async ({
    page,
  }) => {
    await at(page, "purpose", { clis: [] });
    await card(page, /^Meetings/).click();
    await expect(card(page, /^Workflows/)).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    await card(page, /^Workflows/).click();
    await expect(card(page, /^Meetings/)).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await expect(
      page.getByText("Nutzt dein Claude- oder ChatGPT-Abo"),
    ).toBeVisible();
  });

  test("what's unpicked is switched off; Workflows turn on the tasks workflow with the CLI found", async ({
    page,
  }) => {
    await at(page, "purpose", { uses: { ...all, workflows: false } });
    await card(page, /^Workflows/).click();
    await card(page, /^Tippfehler/).click();
    await page.getByRole("button", { name: "Weiter" }).click();
    await expect
      .poll(async () => (await args(page, "change_autocorrect_setting")).at(-1))
      .toEqual({ enabled: false });
    await expect
      .poll(() => args(page, "workflows_set_tasks"))
      .toEqual([{ on: true, agent: "claude" }]);
    expect((await saved(page)).uses).toEqual({ ...all, autocorrect: false });
  });

  test("without a CLI, Workflows stay off until one is there", async ({
    page,
  }) => {
    await at(page, "purpose", { clis: [] });
    await page.getByRole("button", { name: "Weiter" }).click();
    await expect(
      page.getByRole("heading", { name: /Berechtigung/ }),
    ).toBeVisible();
    expect(await args(page, "workflows_set_tasks")).toEqual([]);
  });

  test("GitHub Copilot alone writes notes but runs no tasks: Workflows stay off", async ({
    page,
  }) => {
    const copilot = {
      provider: "copilot_cli",
      path: "/opt/homebrew/bin/copilot",
      logged_in: true,
    };
    await at(page, "purpose", { clis: [copilot] });
    await expect(
      page.getByText("Nutzt dein Claude- oder ChatGPT-Abo"),
    ).toBeVisible();
    await card(page, /^Workflows/).click();
    await page.getByRole("button", { name: "Weiter" }).click();
    await expect(
      page.getByRole("heading", { name: /Berechtigung/ }),
    ).toBeVisible();
    expect(await args(page, "workflows_set_tasks")).toEqual([]);
  });
});

test.describe("Permissions follow the uses", () => {
  test("everything: microphone, accessibility, system sound; no Screen", async ({
    page,
  }) => {
    await at(page, "permissions", { lang: "en" });
    for (const row of ["Microphone", "Accessibility", "System sound"])
      await expect(page.getByText(row, { exact: true })).toBeVisible();
    await expect(page.getByText("Screen", { exact: true })).toHaveCount(0);
    await shot(page, "permissions-all");
  });

  test("Dictation only (and typos): microphone and accessibility", async ({
    page,
  }) => {
    await at(page, "permissions", {
      lang: "en",
      uses: { ...all, meetings: false, workflows: false },
    });
    await expect(
      page.getByText("Accessibility", { exact: true }),
    ).toBeVisible();
    await expect(page.getByText("System sound", { exact: true })).toHaveCount(
      0,
    );
  });

  test("Meetings only: microphone and system sound, no restart", async ({
    page,
  }) => {
    await at(page, "permissions", {
      lang: "en",
      uses: {
        dictation: false,
        meetings: true,
        autocorrect: false,
        workflows: true,
      },
    });
    await expect(page.getByText("System sound", { exact: true })).toBeVisible();
    await expect(page.getByText("Accessibility", { exact: true })).toHaveCount(
      0,
    );
    await page.getByRole("button", { name: "Allow" }).first().click();
    await expect
      .poll(() => calls(page))
      .toContain("plugin:macos-permissions|request_microphone_permission");
    expect(await calls(page)).not.toContain("request_screen_permission");
    expect((await saved(page)).relaunchPending).toBeUndefined();
  });

  test("typos only: just accessibility, no microphone", async ({ page }) => {
    await at(page, "permissions", {
      lang: "en",
      uses: {
        dictation: false,
        meetings: false,
        autocorrect: true,
        workflows: false,
      },
    });
    await expect(
      page.getByText("Accessibility", { exact: true }),
    ).toBeVisible();
    await expect(page.getByText("Microphone", { exact: true })).toHaveCount(0);
    await expect(page.getByText("For fixing typos.")).toBeVisible();
    await shot(page, "permissions-typos-only");
  });
});

test.describe("Models: speech and meeting notes on one screen", () => {
  test("signed in to GitHub Copilot only: Gemma stays picked, Copilot Auto is one click away", async ({
    page,
  }) => {
    await at(page, "model", {
      clis: [
        {
          provider: "copilot_cli",
          path: "/opt/homebrew/bin/copilot",
          logged_in: true,
        },
      ],
    });
    await expect(
      page.getByRole("radio", { name: /Copilot Auto.*Dein Abo/ }),
    ).toHaveAttribute("aria-checked", "false");
    await expect(
      page.getByRole("radio", { name: /Gemma 4 E4B/ }),
    ).toHaveAttribute("aria-checked", "true");
    await page.getByRole("radio", { name: /Copilot Auto/ }).click();
    await expect(
      page.getByText("Das Transkript geht an GitHub."),
    ).toBeVisible();
  });

  test("signed in to Claude Code: Sonnet is picked, Luna and Gemma below with their score", async ({
    page,
  }) => {
    await at(page, "model");
    await expect(
      page.getByRole("heading", { name: "Deine Modelle" }),
    ).toBeVisible();
    await expect(page.locator("[data-note-model] b")).toHaveText([
      "Claude Sonnet 5.5",
      "GPT-6 Luna",
      "Copilot Auto",
      "Gemma 4 E4B",
    ]);
    await expect(
      page.getByRole("radio", { name: /Claude Sonnet 5\.5.*Dein Abo/ }),
    ).toHaveAttribute("aria-checked", "true");
    await expect(page.getByText(/Eins schreibt mit/)).toHaveCount(0);
    await expect(
      page.getByText("Das Transkript geht an Anthropic."),
    ).toBeVisible();
    // On hover, "Dein Abo" says what Sokki does with it.
    await page.locator('[data-mark="yours"]').hover();
    await expect(
      page.getByText(/Sokki nutzt dein Claude-Abo über Claude Code/).last(),
    ).toBeVisible();
    await shot(page, "models-cli");
    await page.getByRole("radio", { name: /Gemma 4 E4B/ }).click();
    await expect(page.locator("[data-setup-notes-line]")).toHaveText("");
    await shot(page, "models-cli-picked");
    await page.getByRole("radio", { name: /Claude Sonnet 5\.5/ }).click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect
      .poll(async () => (await args(page, "set_meeting_settings")).at(-1))
      .toMatchObject({
        settings: {
          llm_provider: "claude_cli",
          cli_model: "sonnet",
          summary_enabled: true,
        },
      });
    // Gemma comes too: it writes when the account's limit is used up.
    expect(await calls(page)).toContain("pull_meeting_llm");
  });

  test("no CLI: GPT-6 Luna says Sokki installs Codex; Continue sets it up", async ({
    page,
  }) => {
    await at(page, "model", { clis: [] });
    await page.getByRole("radio", { name: /GPT-6 Luna/ }).click();
    await expect(
      page.getByText(
        "Das Transkript geht an OpenAI. Sokki installiert Codex und öffnet die Anmeldung.",
      ),
    ).toBeVisible();
    await shot(page, "models-nocli");
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect
      .poll(async () => (await args(page, "set_up_llm_cli")).at(-1))
      .toMatchObject({ provider: "codex_cli", useModel: null });
    // Gemma stands in meanwhile; once signed in, Codex writes.
    await expect.poll(() => notesBy(page)).toBe("codex_cli");
  });

  test("8 GB: the signed-in subscription is picked, Gemma says why not", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB });
    await expect(
      page.getByRole("radio", { name: /Claude Sonnet/ }),
    ).toHaveAttribute("aria-checked", "true");
    await expect(
      page.getByText("Nicht empfohlen für deinen Mac (8 GB)"),
    ).toBeVisible();
    await shot(page, "models-8gb");
  });

  // Robin, 17.12.2026: no Gemma and no plan → ChatGPT Free is the default
  // (its sign-in page also makes the account); Copilot only when it is
  // already installed (docs/research/free-llm-onboarding-2026-12.md).
  test("8 GB without a plan: the free card picks ChatGPT and sets it up in place", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await expect(card).toContainText("Kostenlos, ohne Download");
    await expect(
      card.getByRole("radio", { name: /GPT-6 Luna/ }),
    ).toHaveAttribute("aria-checked", "true");
    await expect(page.getByRole("radio", { name: /Copilot/ })).toHaveCount(0);
    // Gemma stays in view, saying why it isn't the pick (Robin, 18.12.).
    const gemma = page.locator("[data-setup-free-gemma]");
    await expect(
      gemma.getByRole("radio", { name: /Gemma 4 E4B/ }),
    ).toHaveAttribute("aria-checked", "false");
    await expect(gemma).toContainText("Nicht empfohlen für deinen Mac (8 GB)");
    await expect(gemma).toContainText("schwächere Notizen");
    await expect(page.locator("[data-setup-free-others]")).toHaveText(
      /^Mit Abo: Claude Sonnet 5\.5$/,
    );
    await shot(page, "models-free");
    // Opened, everything still fits above the footer (clicks would fail).
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await shot(page, "models-free-open");
    await card.getByRole("radio", { name: /GPT-6 Luna/ }).click();
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect
      .poll(async () => (await args(page, "set_up_llm_cli")).at(-1))
      .toMatchObject({ provider: "codex_cli", useModel: null });
    await expect(card.getByText(/Melde dich auf der Seite an/)).toBeVisible();
    await expect(
      card.getByRole("button", { name: "Seite wieder öffnen" }),
    ).toBeVisible();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await expect(card.getByText("Codex installiert")).toBeVisible();
    await shot(page, "models-free-done");
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    // Set up once, from the card; no second run on "Weiter", which
    // switches the notes.
    expect(await args(page, "set_up_llm_cli")).toHaveLength(1);
    await expect.poll(() => notesBy(page)).toBe("codex_cli");
  });

  test("8 GB with Copilot CLI installed: Copilot first, sign in to GitHub", async ({
    page,
  }) => {
    await at(page, "model", {
      memory: 8 * GiB,
      clis: [
        {
          provider: "copilot_cli",
          path: "/opt/homebrew/bin/copilot",
          logged_in: false,
        },
      ],
    });
    const card = page.locator("[data-setup-free-card]");
    const radios = card.getByRole("radio");
    await expect(radios).toHaveCount(2);
    await expect(radios.nth(0)).toContainText("Copilot Auto");
    await expect(radios.nth(0)).toContainText("schon installiert");
    await expect(radios.nth(0)).toHaveAttribute("aria-checked", "true");
    await expect(radios.nth(1)).toContainText("GPT-6 Luna");
    // Two free rows leave no room: Gemma waits behind "others".
    await expect(page.locator("[data-setup-free-gemma]")).toHaveCount(0);
    await expect(page.locator("[data-setup-free-others]")).toContainText(
      "Gemma 4 E4B",
    );
    await shot(page, "models-free-copilot");
    await page.getByRole("button", { name: "Bei GitHub anmelden" }).click();
    await expect
      .poll(async () => (await args(page, "set_up_llm_cli")).at(-1))
      .toMatchObject({ provider: "copilot_cli" });
    // Already installed: no install step in the card.
    await expect(card.getByText("Angemeldet mit GitHub")).toBeVisible();
    await expect(card.getByText("Copilot CLI installiert")).toHaveCount(0);
  });

  test("8 GB without a plan: a failed set-up can be retried or left for another model", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await page.evaluate(() => {
      (window as unknown as { __setUpFails: boolean }).__setUpFails = true;
    });
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    const card = page.locator("[data-setup-free-card]");
    await expect(
      card.getByText("Codex ließ sich nicht einrichten."),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Kostenlos einrichten" }),
    ).toBeVisible();
    // The other models stay reachable, and picking Gemma keeps the card.
    await page.locator("[data-setup-free-others]").click();
    await page.getByRole("radio", { name: /Gemma 4 E4B/ }).click();
    await expect(
      card.getByRole("radio", { name: /GPT-6 Luna/ }),
    ).toHaveAttribute("aria-checked", "false");
    await card.getByRole("radio", { name: /GPT-6 Luna/ }).click();
    await page.evaluate(() => {
      (window as unknown as { __setUpFails: boolean }).__setUpFails = false;
    });
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    expect(await args(page, "set_up_llm_cli")).toHaveLength(2);
  });

  test("Intel Mac without a plan: the free card leads, but nothing is picked for them", async ({
    page,
  }) => {
    await at(page, "model", { builtin: "unavailable", clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await expect(
      card.getByRole("radio", { name: /GPT-6 Luna/ }),
    ).toHaveAttribute("aria-checked", "false");
    // Nothing listed runs on this computer: the line doesn't say so.
    await expect(page.locator("[data-setup-free-others]")).toHaveText(
      /^Mit Abo: Claude Sonnet 5\.5/,
    );
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    expect(await args(page, "set_up_llm_cli")).toHaveLength(0);
    expect(await args(page, "set_meeting_settings")).toHaveLength(0);
  });

  test("Intel Mac with Codex signed in: offered, not picked, and the card says so", async ({
    page,
  }) => {
    await at(page, "model", {
      builtin: "unavailable",
      clis: [
        {
          provider: "codex_cli",
          path: "/usr/local/bin/codex",
          logged_in: true,
        },
      ],
    });
    const card = page.locator("[data-setup-free-card]");
    await expect(card).toContainText(
      "Wähle es, wenn das Transkript an OpenAI gehen darf.",
    );
    await expect(
      card.getByRole("radio", { name: /GPT-6 Luna/ }),
    ).toHaveAttribute("aria-checked", "false");
  });

  test("8 GB, Codex installed with an unknown sign-in: it goes through the sign-in", async ({
    page,
  }) => {
    await at(page, "model", {
      memory: 8 * GiB,
      clis: [
        {
          provider: "codex_cli",
          path: "/usr/local/bin/codex",
          logged_in: null,
        },
      ],
    });
    await page.getByRole("button", { name: "Bei ChatGPT anmelden" }).click();
    await expect
      .poll(async () => (await args(page, "set_up_llm_cli")).at(-1))
      .toMatchObject({ provider: "codex_cli" });
    expect(await args(page, "set_meeting_settings")).toHaveLength(0);
  });

  test("Intel Mac: after a set-up from the card, Back and forward keep it picked", async ({
    page,
  }) => {
    await at(page, "model", { builtin: "unavailable", clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await card.getByRole("radio", { name: /GPT-6 Luna/ }).click();
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await page.getByRole("button", { name: "Zurück" }).click();
    await page.getByRole("button", { name: "Später" }).click();
    await expect(
      card.getByRole("radio", { name: /GPT-6 Luna/ }),
    ).toHaveAttribute("aria-checked", "true");
    await expect(card).toContainText(
      "Dein ChatGPT-Konto schreibt deine Notizen",
    );
  });

  test("8 GB: set up from the card, then no notes after all puts the old model back", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    // Nothing writes with Codex, also once its set-up has ended.
    await page.waitForTimeout(1200);
    expect(await notesBy(page)).not.toBe("codex_cli");
  });

  test("8 GB: a click before the CLI scan shows the free card, installs nothing", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      (window as unknown as { __slow: Record<string, number> }).__slow = {
        find_llm_clis: 1500,
      };
    });
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    // The button answers at once, before the scan is back.
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect(
      page.getByRole("button", { name: "Wird eingerichtet …" }),
    ).toBeVisible();
    // The scan brings up the card the person hasn't seen: it shows and waits.
    await expect(
      page.getByRole("button", { name: "Kostenlos einrichten" }),
    ).toBeVisible();
    expect(await args(page, "set_up_llm_cli")).toHaveLength(0);
  });

  test("Intel Mac: a click before the CLI scan stops at the free card", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      (window as unknown as { __slow: Record<string, number> }).__slow = {
        find_llm_clis: 1500,
      };
    });
    await at(page, "model", { builtin: "unavailable", clis: [] });
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect(
      page.getByRole("button", { name: "Wird eingerichtet …" }),
    ).toBeVisible();
    // The card comes up and the screen stays: the person decides first.
    await expect(page.locator("[data-setup-free-card]")).toBeVisible();
    await expect(
      page.getByRole("button", { name: /herunterladen|Weiter/ }),
    ).toBeVisible();
    await expect(
      page.getByRole("heading", { name: "Deine Modelle" }),
    ).toBeVisible();
    expect(await args(page, "set_up_llm_cli")).toHaveLength(0);
  });

  test("8 GB, Copilot signed in to an account without a plan: says how to turn it on", async ({
    page,
  }) => {
    await at(page, "model", {
      memory: 8 * GiB,
      clis: [
        {
          provider: "copilot_cli",
          path: "/opt/homebrew/bin/copilot",
          logged_in: false,
        },
      ],
    });
    await page.evaluate(() => {
      (window as unknown as { __setUpFails: string }).__setUpFails =
        "octo-test has no GitHub Copilot plan yet: turn on Copilot Free (or a paid plan) at https://github.com/settings/copilot";
    });
    await page.getByRole("button", { name: "Bei GitHub anmelden" }).click();
    const card = page.locator("[data-setup-free-card]");
    await expect(
      card.getByRole("button", { name: "Copilot Free einschalten" }),
    ).toBeVisible();
    await expect(card.getByText(/ließ sich nicht einrichten/)).toHaveCount(0);
  });

  test("8 GB: set up from the card, Back and forward, then no notes still puts the old model back", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await page.getByRole("button", { name: "Zurück" }).click();
    await page.getByRole("button", { name: "Später" }).click();
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    // Nothing writes with Codex, also once its set-up has ended.
    await page.waitForTimeout(1200);
    expect(await notesBy(page)).not.toBe("codex_cli");
  });

  test("8 GB: Continue during the card's set-up, then Back and no notes puts the old model back", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await page.getByRole("button", { name: "Zurück" }).click();
    const card = page.locator("[data-setup-free-card]");
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    // Nothing writes with Codex, also once its set-up has ended.
    await page.waitForTimeout(1200);
    expect(await notesBy(page)).not.toBe("codex_cli");
  });

  test("8 GB: after the card's set-up, Continue, Back and no notes puts the old model back", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await page.getByRole("button", { name: "Zurück" }).click();
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    // Nothing writes with Codex, also once its set-up has ended.
    await page.waitForTimeout(1200);
    expect(await notesBy(page)).not.toBe("codex_cli");
  });

  test("8 GB: no notes after the card's set-up stays chosen after Back", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await page.getByRole("button", { name: "Zurück" }).click();
    await expect(
      card.getByRole("radio", { name: /GPT-6 Luna/ }),
    ).toHaveAttribute("aria-checked", "false");
  });

  test("8 GB: a click before the Mac's memory is known doesn't start Gemma", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      (window as unknown as { __slow: Record<string, number> }).__slow = {
        summary_model_setup: 1500,
      };
    });
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect(
      page.getByRole("button", { name: "Kostenlos einrichten" }),
    ).toBeVisible();
    expect(await args(page, "pull_meeting_llm")).toHaveLength(0);
    expect(await args(page, "set_up_llm_cli")).toHaveLength(0);
  });

  test("8 GB: Continue during the card's set-up: its end switches the notes", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    expect(await notesBy(page)).not.toBe("codex_cli");
    await expect.poll(() => notesBy(page)).toBe("codex_cli");
  });

  test("8 GB: Gemma, then Back and no notes puts the old notes back", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    const first = await notesBy(page);
    await page.locator("[data-setup-free-others]").click();
    await page.getByRole("radio", { name: /Gemma 4 E4B/ }).click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect.poll(() => notesBy(page)).toBe("builtin");
    await page.getByRole("button", { name: "Zurück" }).click();
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect.poll(() => notesBy(page)).toBe(first);
  });

  test("8 GB: Continue during the set-up, Back and Back again: its end still switches the notes", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await page.getByRole("button", { name: "Zurück" }).click();
    await page.getByRole("button", { name: "Zurück" }).click();
    await expect.poll(() => notesBy(page)).toBe("codex_cli");
  });

  test("8 GB: set up from the card, then Gemma after all: Gemma writes", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    const card = page.locator("[data-setup-free-card]");
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    await page.locator("[data-setup-free-others]").click();
    await page.getByRole("radio", { name: /Gemma 4 E4B/ }).click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect
      .poll(async () => {
        const last = (await args(page, "set_meeting_settings")).at(-1) as
          | { settings: { llm_provider: string } }
          | undefined;
        return last?.settings.llm_provider;
      })
      .toBe("builtin");
  });

  test("Back, then forward during the sign-in joins the running set-up", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await page.getByRole("button", { name: "Kostenlos einrichten" }).click();
    await page.getByRole("button", { name: "Zurück" }).click();
    await page.getByRole("button", { name: "Später" }).click();
    const card = page.locator("[data-setup-free-card]");
    // Still the one being set up, and its end arrives here.
    await expect(
      card.getByRole("radio", { name: /GPT-6 Luna/ }),
    ).toHaveAttribute("aria-checked", "true");
    await expect(card.getByText("Angemeldet mit ChatGPT")).toBeVisible();
    expect(await args(page, "set_up_llm_cli")).toHaveLength(1);
  });

  test("8 GB without a plan: the folded line opens the other models", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await expect(
      page.getByRole("radio", { name: /Claude Sonnet/ }),
    ).toHaveCount(0);
    await page.locator("[data-setup-free-others]").click();
    await page.getByRole("radio", { name: /Claude Sonnet/ }).click();
    await expect(
      page.getByRole("button", { name: /herunterladen|Weiter/ }),
    ).toBeVisible();
    await expect(
      page.locator("[data-setup-free-card]").getByRole("radio", {
        name: /GPT-6 Luna/,
      }),
    ).toHaveAttribute("aria-checked", "false");
  });

  test("8 GB without a plan: the open list has a way out without notes", async ({
    page,
  }) => {
    await at(page, "model", { memory: 8 * GiB, clis: [] });
    await page.locator("[data-setup-free-others]").click();
    await page.locator("[data-setup-free-later]").click();
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    expect(await args(page, "set_up_llm_cli")).toHaveLength(0);
    expect(await args(page, "set_meeting_settings")).toHaveLength(0);
  });

  test("Intel Mac: no Gemma tile; Claude Code recommended, and picking it cleans dictations too", async ({
    page,
  }) => {
    await at(page, "model", { builtin: "unavailable" });
    await expect(page.getByRole("radio", { name: /Gemma/ })).toHaveCount(0);
    await expect(
      page.getByRole("radio", { name: /Claude Sonnet.*Empfohlen/ }),
    ).toHaveAttribute("aria-checked", "false");
    await shot(page, "models-intel");
    await page.getByRole("radio", { name: /Claude Sonnet/ }).click();
    await expect(
      page.getByText(/Deine Transkripte und Diktate gehen an Anthropic/),
    ).toBeVisible();
    await expect(page.getByText(/schreibt Gemma/)).toHaveCount(0);
    await shot(page, "models-intel-picked");
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    await expect
      .poll(async () => (await args(page, "set_meeting_settings")).at(-1))
      .toMatchObject({
        settings: { llm_provider: "claude_cli", summary_enabled: true },
      });
    await expect
      .poll(
        async () => await args(page, "change_dictation_cleanup_cli_setting"),
      )
      .toEqual([{ enabled: true }]);
    expect(await calls(page)).not.toContain("pull_meeting_llm");
  });

  test("Intel Mac, set up later: nothing is sent anywhere", async ({
    page,
  }) => {
    await at(page, "model", { builtin: "unavailable" });
    await page.getByRole("button", { name: /herunterladen|Weiter/ }).click();
    expect(await args(page, "set_meeting_settings")).toHaveLength(0);
    expect(await calls(page)).not.toContain("pull_meeting_llm");
    expect(await calls(page)).not.toContain(
      "change_dictation_cleanup_cli_setting",
    );
  });

  test("Dictation only keeps the speech model screen", async ({ page }) => {
    await at(page, "model", {
      lang: "en",
      uses: { ...all, meetings: false, workflows: false },
    });
    await expect(
      page.getByRole("heading", { name: "Your models" }),
    ).toHaveCount(0);
    await expect(page.getByText(/Gemma/)).toHaveCount(0);
  });
});

/** The speech model setup picks by machine (src/lib/models/machine.ts,
 * Robin 10 Dec 2026): Cohere Transcribe 2 where it's fast enough, else
 * Parakeet Ultra; the other one always second, with its pros and cons. */
test.describe("speech model by machine", () => {
  const speech = (
    page: Page,
    machine: Record<string, unknown>,
    languages = ["de", "en"],
  ) =>
    open(page, {
      lang: "de",
      theme: "dark",
      machine,
      setup: {
        saved: {
          step: "model",
          uses: { ...all, meetings: false, workflows: false },
          languages,
          systemSoundAsked: true,
        },
      },
      perms: none,
      extra: { get_available_models: MODELS },
    });
  const radios = (page: Page) => page.getByRole("radio");

  test("Mac with 16 GB: Cohere Transcribe 2 first, Parakeet Ultra second", async ({
    page,
  }) => {
    await speech(page, {
      os: "macos",
      arch: "aarch64",
      apple_silicon: true,
      chip: "Apple M1 Pro",
      logical_cores: 10,
      memory_bytes: 16 * GiB,
      gpus: [],
    });
    await expect(radios(page)).toHaveCount(2);
    await expect(radios(page).nth(0)).toContainText("Cohere Transcribe 2");
    await expect(radios(page).nth(0)).toContainText(
      "Bis zu halb so viele Fehler",
    );
    await expect(radios(page).nth(1)).toContainText("Parakeet");
    await expect(radios(page).nth(1)).toContainText("schwächer bei Lärm");
    await shot(page, "speech-strong-mac");
  });

  // Robin, 11 Dec 2026: half English, half German, and English-only
  // people on a 16 GB Mac get the multilingual Cohere 2 too, not the
  // package's English Parakeet or Cohere 2 nano.
  const mac16 = {
    os: "macos",
    arch: "aarch64",
    apple_silicon: true,
    chip: "Apple M2",
    logical_cores: 8,
    memory_bytes: 16 * GiB,
    gpus: [],
  };
  test("Mac with 16 GB, English only: Cohere Transcribe 2 first, Parakeet English second", async ({
    page,
  }) => {
    await speech(page, mac16, ["en"]);
    await expect(radios(page)).toHaveCount(2);
    await expect(radios(page).nth(0)).toContainText("Cohere Transcribe 2");
    await expect(radios(page).nth(0)).not.toContainText("nano");
    await expect(radios(page).nth(1)).toContainText("Parakeet");
  });
  test("Mac with 16 GB, English and German: Cohere Transcribe 2 first, not nano", async ({
    page,
  }) => {
    await speech(page, mac16, ["en", "de"]);
    await expect(radios(page)).toHaveCount(2);
    await expect(radios(page).nth(0)).toContainText("Cohere Transcribe 2");
    await expect(radios(page).nth(0)).not.toContainText("nano");
    await expect(radios(page).nth(1)).toContainText("Parakeet");
  });

  test("Mac with 8 GB: Parakeet Ultra first, Cohere Transcribe 2 as Genauer", async ({
    page,
  }) => {
    await speech(page, {
      os: "macos",
      arch: "aarch64",
      apple_silicon: true,
      chip: "Apple M1",
      logical_cores: 8,
      memory_bytes: 8 * GiB,
      gpus: [],
    });
    await expect(radios(page).nth(0)).toContainText("Parakeet");
    await expect(radios(page).nth(1)).toContainText("Cohere Transcribe 2");
    await expect(radios(page).nth(1)).toContainText(/Genauer/i);
    await expect(radios(page).nth(1)).toContainText("Besser bei Lärm");
    await shot(page, "speech-standard-mac");
  });

  test("Windows office PC without a graphics card: Parakeet Ultra first", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      os: "windows",
      machine: {
        os: "windows",
        arch: "x86_64",
        apple_silicon: false,
        chip: "Intel(R) Core(TM) i5-8500 CPU @ 3.00GHz",
        logical_cores: 6,
        memory_bytes: 16 * GiB,
        gpus: [
          { name: "Intel(R) UHD Graphics 630", integrated: true, vram_mb: 0 },
        ],
      },
      setup: {
        saved: {
          step: "model",
          uses: { ...all, meetings: false, workflows: false },
          languages: ["de", "en"],
          systemSoundAsked: true,
        },
      },
      perms: none,
      extra: { get_available_models: MODELS },
    });
    await expect(radios(page).nth(0)).toContainText("Parakeet");
    await expect(radios(page).nth(1)).toContainText("Cohere Transcribe 2");
    await shot(page, "speech-windows-office");
  });
});

test.describe("the whole way", () => {
  test("Meetings only ends after Models; Dictation goes on to the practice", async ({
    page,
  }) => {
    await at(page, "model", {
      lang: "en",
      uses: {
        dictation: false,
        meetings: true,
        autocorrect: false,
        workflows: false,
      },
    });
    await page.getByRole("button", { name: /^(Download|Continue)/ }).click();
    await expect.poll(() => calls(page)).toContain("complete_onboarding");
  });

  test("returning user: Welcome back sits in the top bar, not over the title", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      setup: {
        saved: {
          step: "permissions",
          uses: all,
          systemSoundAsked: true,
          welcomeBack: true,
        },
      },
      perms: { mic: true, acc: true, scr: false },
    });
    const note = page.getByText(/Willkommen zurück/);
    await expect(note).toBeVisible();
    const title = page.getByRole("heading").first();
    const n = (await note.boundingBox())!;
    const h = (await title.boundingBox())!;
    expect(n.y + n.height).toBeLessThanOrEqual(h.y);
    await shot(page, "welcome-back-de");
  });
});

test.describe("Try it waits for the speech model (first-impression, 3.12.2026)", () => {
  const speech = MODELS.find((m: any) => /parakeet-unified-en/.test(m.id))!;
  // Setup keeps the catalog's id; the app's list the repository's.
  const catalogId = "parakeet-unified-en-0.6b";

  test("while it downloads, the footer says how far it is", async ({
    page,
  }) => {
    await open(page, {
      lang: "en",
      theme: "dark",
      setup: {
        saved: {
          step: "try",
          uses: all,
          systemSoundAsked: true,
          downloadId: catalogId,
        },
      },
      perms: { mic: true, acc: true, scr: false },
      extra: {
        get_available_models: MODELS.map((m: any) =>
          m.id === speech.id
            ? { ...m, is_downloading: true, partial_size: 300 }
            : m,
        ),
      },
    });
    await expect(
      page.getByRole("heading", { name: "Give it a try!" }),
    ).toBeVisible();
    await expect(
      page.getByRole("status").filter({ hasText: /Downloading|Checking/ }),
    ).toBeVisible();
    await shot(page, "try-downloading");
  });

  test("a stopped download offers Retry instead of a dead end", async ({
    page,
  }) => {
    await open(page, {
      lang: "en",
      theme: "dark",
      setup: {
        saved: {
          step: "try",
          uses: all,
          systemSoundAsked: true,
          downloadId: catalogId,
        },
      },
      perms: { mic: true, acc: true, scr: false },
      extra: { get_available_models: MODELS },
    });
    await expect(page.getByText(/stopped downloading/)).toBeVisible();
    await shot(page, "try-retry");
    await page.getByRole("button", { name: "Retry download" }).click();
    await expect.poll(() => calls(page)).toContain("download_model");
  });
});

test("after setup with Meetings, the Meetings page opens, not Your data", async ({
  page,
}) => {
  await at(page, "model", {
    lang: "en",
    uses: {
      dictation: false,
      meetings: true,
      autocorrect: false,
      workflows: false,
    },
  });
  await page.getByRole("button", { name: /^(Download|Continue)/ }).click();
  await expect.poll(() => calls(page)).toContain("complete_onboarding");
  await expect(
    page.getByRole("heading", { name: "Meetings", level: 1 }),
  ).toBeVisible();
  await expect(page.getByRole("heading", { name: "Your data" })).toHaveCount(0);
  await shot(page, "after-setup-meetings");
});

// "Sokki besser machen?" on its own step after the models (Robin 5 Dec
// 2026 picked E: one plain question with two equal buttons; only after a
// yes, texts and the sound of dictations, both off). Before: three tiles,
// and before that a row squeezed under the four use cards.
test.describe("Sokki besser machen? (its own step, once)", () => {
  const answers = (page: Page) =>
    page.evaluate(() =>
      ((window as any).__args as [string, any][])
        .filter(
          ([c]) => c === "optin_setup_answer" || c === "voice_data_set_choice",
        )
        .map(([c, a]) => [c, a]),
    );
  const atShare = (page: Page, lang: "de" | "en" = "de") =>
    at(page, "share", { lang, extra: { optin_setup_due: true } });

  test("one question, Nein danke and Ja, teilen the same size", async ({
    page,
  }) => {
    await atShare(page);
    const no = page.getByRole("button", { name: "Nein danke" });
    const yes = page.getByRole("button", { name: "Ja, teilen" });
    const [a, b] = [await no.boundingBox(), await yes.boundingBox()];
    expect(Math.round(a!.width)).toBe(Math.round(b!.width));
    expect(Math.round(a!.height)).toBe(Math.round(b!.height));
    // nothing more to read before the answer, and no "Weiter" to skip it
    await expect(page.getByText("Noch mehr helfen?")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Weiter" })).toHaveCount(0);
    await shot(page, "share-de");
  });

  test("Nein danke answers no in one click and turns nothing on", async ({
    page,
  }) => {
    await atShare(page);
    await page.getByRole("button", { name: "Nein danke" }).click();
    await expect
      .poll(() => answers(page))
      .toEqual([["optin_setup_answer", { yes: false }]]);
    await expect(
      page.getByRole("heading", { name: "Sokki besser machen?" }),
    ).toHaveCount(0);
  });

  test("Ja, teilen: metadata only, the extras stay off", async ({ page }) => {
    await atShare(page);
    await page.getByRole("button", { name: "Ja, teilen" }).click();
    await expect(page.getByText("Noch mehr helfen?")).toBeVisible();
    const texts = page.getByRole("checkbox", { name: "Auch meine Texte" });
    const sound = page.getByRole("checkbox", {
      name: "Auch den Ton meiner Diktate",
    });
    await expect(texts).not.toBeChecked();
    await expect(sound).not.toBeChecked();
    // the sound comes with the texts: off and locked until they're on
    await expect(sound).toBeDisabled();
    await shot(page, "share-yes-de");
    await page.getByRole("button", { name: "Weiter" }).click();
    await expect
      .poll(() => answers(page))
      .toEqual([["optin_setup_answer", { yes: true }]]);
  });

  test("Auch meine Texte also turns on Share my texts", async ({ page }) => {
    await atShare(page);
    await page.getByRole("button", { name: "Ja, teilen" }).click();
    await page
      .getByRole("checkbox", { name: "Auch meine Texte" })
      .locator("xpath=..")
      .click();
    await expect(
      page.getByText("Nur um Sokki zu verbessern. Nie verkauft."),
    ).toBeVisible();
    await shot(page, "share-texts-de");
    await page
      .getByRole("button", { name: "Was geteilt wird" })
      .first()
      .click();
    await expect(
      page.getByText(/Nie Audio\. Sokki nutzt ihn nur/),
    ).toBeVisible();
    await page.getByRole("button", { name: "OK" }).click();
    await page.getByRole("button", { name: "Weiter" }).click();
    await expect
      .poll(() => answers(page))
      .toEqual([
        ["optin_setup_answer", { yes: true }],
        ["voice_data_set_choice", { choice: "texts", on: true }],
      ]);
  });

  test("Auch den Ton meiner Diktate: texts and the sound, never meetings", async ({
    page,
  }) => {
    await atShare(page);
    await page.getByRole("button", { name: "Ja, teilen" }).click();
    await page
      .getByRole("checkbox", { name: "Auch meine Texte" })
      .locator("xpath=..")
      .click();
    const sound = page.getByRole("checkbox", {
      name: "Auch den Ton meiner Diktate",
    });
    await expect(sound).toBeEnabled();
    await sound.locator("xpath=..").click();
    await expect(sound).toBeChecked();
    await expect(
      page.getByText("Nur um Sokki zu testen und zu verbessern. Nie verkauft."),
    ).toBeVisible();
    await shot(page, "share-audio-de");
    await page.getByRole("button", { name: "Was geteilt wird" }).nth(1).click();
    await expect(page.getByText(/Nie Ton aus Meetings\./)).toBeVisible();
    await shot(page, "share-audio-sheet-de");
    await page.getByRole("button", { name: "OK" }).click();
    // texts off takes the sound with it
    await page
      .getByRole("checkbox", { name: "Auch meine Texte" })
      .locator("xpath=..")
      .click();
    await expect(sound).not.toBeChecked();
    await page
      .getByRole("checkbox", { name: "Auch meine Texte" })
      .locator("xpath=..")
      .click();
    await sound.locator("xpath=..").click();
    await page.getByRole("button", { name: "Weiter" }).click();
    await expect
      .poll(() => answers(page))
      .toEqual([
        ["optin_setup_answer", { yes: true }],
        ["voice_data_set_choice", { choice: "texts", on: true }],
        ["voice_data_set_choice", { choice: "dictation_audio", on: true }],
      ]);
  });

  test("Ändern goes back to the question with everything off", async ({
    page,
  }) => {
    await atShare(page);
    await page.getByRole("button", { name: "Ja, teilen" }).click();
    await page
      .getByRole("checkbox", { name: "Auch meine Texte" })
      .locator("xpath=..")
      .click();
    await page.getByRole("button", { name: "Ändern" }).click();
    await page.getByRole("button", { name: "Nein danke" }).click();
    await expect
      .poll(() => answers(page))
      .toEqual([["optin_setup_answer", { yes: false }]]);
  });

  test("English", async ({ page }) => {
    await atShare(page, "en");
    await expect(
      page.getByRole("heading", { name: "Help make Sokki better?" }),
    ).toBeVisible();
    await shot(page, "share-en");
  });

  test("never on What for", async ({ page }) => {
    await at(page, "purpose", { extra: { optin_setup_due: true } });
    await expect(page.getByText("Sokki besser machen?")).toHaveCount(0);
  });

  test("skipped when it isn't due", async ({ page }) => {
    await at(page, "share");
    await expect(
      page.getByRole("heading", { name: "Sokki besser machen?" }),
    ).toHaveCount(0);
  });
});

// "Alles bereit" in German ran into the picture below on two lines (seen
// 4 Dec 2026); the subtitle stays on one line.
test("Alles bereit: the German subtitle fits one line", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    setup: { saved: { step: "try", uses: all } },
  });
  await page.getByRole("button", { name: "Überspringen" }).click();
  await expect(page.getByRole("heading", { name: "Alles bereit" })).toBeVisible(
    {
      timeout: 5000,
    },
  );
  await page.waitForTimeout(1500);
  const sub = page.getByText(/Sokki ist jetzt in der Menüleiste/);
  const box = await sub.boundingBox();
  expect(box!.height).toBeLessThan(40);
  await shot(page, "all-set-de");
});
