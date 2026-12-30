import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";
import { catalog } from "@handy-computer/models";
import { readFileSync } from "node:fs";

// "Erst ausprobieren, dann Berechtigungen" (card try-first-permissions,
// Robin 25 Dec 2026): four ways to let a new user see Sokki transcribe
// before macOS asks for anything. Design exploration, not a regression
// test: the real setup screens (fake app, made-up data) with only the new
// part drawn into them. Research: docs/research/try-first-permissions-2026-12.md.
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/try-first-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/try-first-versions";
const GiB = 2 ** 30;

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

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

const all = {
  dictation: true,
  meetings: true,
  autocorrect: true,
  workflows: false,
};

/** Setup on `step`, nothing allowed yet, a 16 GB Apple silicon Mac. */
const at = (
  page: Page,
  step: string,
  perms = { mic: false, acc: false, scr: false },
) =>
  open(page, {
    lang: "de",
    theme: "dark",
    machine: {
      os: "macos",
      arch: "aarch64",
      apple_silicon: true,
      chip: "Apple M1 Pro",
      logical_cores: 10,
      memory_bytes: 16 * GiB,
      gpus: [],
    },
    setup: { saved: { step, uses: all, systemSoundAsked: false } },
    perms,
    extra: {
      get_available_models: MODELS,
      summary_model_setup: {
        memory_bytes: 16 * GiB,
        builtin: "missing",
        download: null,
      },
      find_llm_clis: [],
    },
  });

const shot = async (page: Page, name: string) => {
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${OUT}/${name}.png` });
};

for (const step of ["purpose", "permissions", "model", "try"]) {
  test(`today ${step}`, async ({ page }) => {
    await at(page, step);
    await shot(page, `today-${step}`);
  });
}

/** Runs `fn` in the page with `a`; `q` and `qa` are querySelector(All). */
async function draw(page: Page, fn: string, a: unknown = null) {
  await page.locator("h1").first().waitFor();
  await page.waitForTimeout(600);
  await page.evaluate(
    ([fn, a]) => {
      const q = (s: string) => document.querySelector(s) as HTMLElement;
      const qa = (s: string) =>
        [...document.querySelectorAll(s)] as HTMLElement[];
      // eslint-disable-next-line no-new-func
      new Function("q", "qa", "a", fn)(q, qa, a);
    },
    [fn, a] as const,
  );
  await page.waitForTimeout(250);
}

// Shared pieces, written into the page.
const LIB = `
  window.dots = (i, n) => {
    const d = q('[role="img"][aria-label^="Schritt"]');
    d.setAttribute("aria-label", "Schritt " + (i + 1) + " von " + n);
    const t = d.firstElementChild;
    d.innerHTML = "";
    for (let k = 0; k < n; k++) {
      const e = t.cloneNode();
      e.className = t.className.replace(/w-\\[\\d+px\\] bg-[\\w-]+/, "") +
        (k < i ? " w-[14px] bg-ink-3" : k === i ? " w-[28px] bg-background-ui" : " w-[14px] bg-line");
      d.appendChild(e);
    }
  };
  window.head = (h, p) => { q("h1").textContent = h; q("h1 + p").textContent = p; };
  window.page = (html) => {
    const t = q(".try-note-page");
    const d = document.createElement("div");
    d.className = t.className;
    d.style.whiteSpace = "pre-wrap";
    d.innerHTML = html;
    t.replaceWith(d);
  };
  window.say = (html, w) => {
    q(".try-say-main").innerHTML = html;
    qa(".try-eased, .try-eased-inner").forEach((e) => { e.style.width = w + "px"; e.style.height = ""; });
  };
  window.buttons = (left, right, primary) => {
    const f = qa("button").filter((b) => ["Zurück", "Überspringen", "Weiter"].includes(b.textContent.trim()) || b.textContent.includes("herunterladen"));
    const back = f.find((b) => b.textContent.trim() === "Zurück");
    const next = f.find((b) => b !== back);
    if (back) back.textContent = left ?? "Zurück";
    if (next) {
      next.textContent = right;
      if (primary) next.className = "font-medium rounded-lg border px-4 py-2 text-base text-white bg-background-ui border-background-ui";
    }
  };
  window.tail = (s) => '<span class="text-ink-3">' + s + "</span>";
  window.MIC = '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19v3"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><rect x="9" y="2" width="6" height="13" rx="3"/></svg>';
  window.PLAY = '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 4l14 8-14 8z"/></svg>';
  window.micButton = (label) => '<span class="inline-flex items-center gap-[6px] rounded-full px-[12px] py-[5px] align-middle text-[14px] font-semibold text-white bg-background-ui">' + MIC + label + "</span>";
  window.bar = (pct) => '<span class="mt-[8px] block h-[4px] w-full overflow-hidden rounded-[2px] bg-line"><span class="block h-full bg-background-ui" style="width:' + pct + '%"></span></span>';
  window.chip = (s) => '<span class="ms-[8px] rounded-md border border-line px-[6px] py-[1px] align-middle text-[11px] font-medium text-ink-3">' + s + "</span>";
`;

const CLIP_DE_DONE = "Hallo, ich bin Sokki. Ich schreibe mit, was du sagst, ";
const CLIP_DE_TAIL = "direkt auf diesem Mac";

// A: the clip plays in Try it's frame right after Models (the download's
// wait is there today anyway), then the person dictates in the same note
// with a click (microphone only); Accessibility comes after it worked.
test("A Probier-Rahmen", async ({ page }) => {
  const base = `${LIB} dots(2, 7);`;
  await at(page, "try");
  await draw(
    page,
    base +
      `
    head("Hör mal, wie Sokki schreibt", "Ein Beispiel, ganz auf diesem Mac. Noch keine Erlaubnis nötig.");
    q(".try-note-title").textContent = "Beispiel";
    page('<span class="text-ink-3">Gleich geht es los …</span>');
    say("Sprachmodell lädt · 41 % von 2,3 GB" + bar(41), 330);
    buttons("Zurück", "Überspringen");`,
  );
  await shot(page, "A-1-laedt");
  await at(page, "try");
  await draw(
    page,
    base +
      `
    head("Hör mal, wie Sokki schreibt", "Ein Beispiel, ganz auf diesem Mac. Noch keine Erlaubnis nötig.");
    q(".try-note-title").textContent = "Beispiel";
    page(a.done + tail(a.tail));
    say('<span style="display:inline-flex;align-items:center;gap:8px">' + PLAY + " Beispiel läuft · 0:06 von 0:11</span>", 300);
    buttons("Zurück", "Selbst probieren", true);`,
    { done: CLIP_DE_DONE, tail: CLIP_DE_TAIL },
  );
  await shot(page, "A-2-beispiel");
  await at(page, "try");
  await draw(
    page,
    `${LIB} dots(3, 7);
    head("Jetzt du", "Klick aufs Mikrofon und sprich. macOS fragt einmal nach dem Mikrofon.");
    page("");
    say(micButton("Klick und sprich") + " Nochmal klicken, wenn du fertig bist.", 470);
    buttons("Zurück", "Überspringen");`,
  );
  await shot(page, "A-3-selbst");
  await at(page, "try");
  await draw(
    page,
    `${LIB} dots(3, 7);
    head("Jetzt du", "Klick aufs Mikrofon und sprich. macOS fragt einmal nach dem Mikrofon.");
    page("Test, eins, zwei. Das ging ja schnell, und alles bleibt auf meinem Mac.");
    say("Klappt! Damit Sokki in jeder App schreibt, braucht es die Bedienungshilfen.", 450);
    buttons("Zurück", "Bedienungshilfen erlauben", true);`,
  );
  await shot(page, "A-4-geklappt");
});

// B: a small taster model (135 MB, English only, ~10 s) transcribes the
// clip on the very first screen, above "What for".
test("B Erster Screen", async ({ page }) => {
  const strip = (body: string) => `${LIB}
    const lead = q('[aria-hidden="true"].min-h-lead');
    const box = document.createElement("div");
    box.className = "rounded-xl border border-line bg-wash text-ink-3";
    box.style.cssText = "width:558px;margin:12px 0 10px;padding:8px 14px;text-align:left;display:flex;align-items:center;gap:10px;font-size:14px;line-height:1.4";
    box.innerHTML = PLAY + '<span style="flex:1;min-width:0;white-space:nowrap;overflow:hidden">' + ${body} + '</span>' + '<span class="rounded-md border border-line text-ink-3" style="font-size:11px;padding:1px 6px;white-space:nowrap">Probemodell · 135 MB · ohne Erlaubnis</span>';
    lead.replaceWith(box);
    q("h1 + p").remove();`;
  await at(page, "purpose");
  await draw(
    page,
    strip(`'Hör mal: Sokki schreibt mit · Probemodell lädt, 62 %'`),
  );
  await shot(page, "B-1-laedt");
  await at(page, "purpose");
  await draw(
    page,
    strip(`'<span class="text-text">' + a.done + '</span>' + tail(a.tail)`),
    { done: "Hi, I'm Sokki. I write down ", tail: "what you say" },
  );
  await shot(page, "B-2-beispiel");
});

// C: the clip runs on Models, under the speech model, once its download
// is in; Continue works meanwhile.
test("C Modelle", async ({ page }) => {
  const box = (body: string) => `${LIB}
    const size = qa("*").filter((e) => /2.3 GB/.test(e.textContent)).pop();
    let row = size;
    while (!/Ändern/.test(row.textContent)) row = row.parentElement;
    const line = document.createElement("div");
    line.className = "text-ink-3";
    line.style.cssText = "display:flex;align-items:center;gap:8px;font-size:13px;line-height:1.4;padding:8px 18px 10px;border-top:1px solid var(--color-line);text-align:left";
    line.innerHTML = PLAY + '<span style="flex:1;min-width:0;white-space:nowrap;overflow:hidden">' + ${body} + '</span>';
    row.appendChild(line);
    row.style.flexWrap = "wrap";
    buttons("Zurück", "Weiter", true);`;
  await at(page, "model");
  await draw(
    page,
    box(
      `'Beispiel startet, sobald Cohere Transcribe 2 da ist · 41 % von 2,3 GB · ohne Erlaubnis'`,
    ),
  );
  await shot(page, "C-1-laedt");
  await at(page, "model");
  await draw(
    page,
    box(`'<span class="text-text">' + a.done + '</span>' + tail(a.tail)`),
    { done: CLIP_DE_DONE, tail: CLIP_DE_TAIL },
  );
  await shot(page, "C-2-beispiel");
});

// D: no clip; right after Models the person speaks into Sokki's own note
// with a click (microphone only), before any other permission.
test("D Selbst zuerst", async ({ page }) => {
  await at(page, "try");
  await draw(
    page,
    `${LIB} dots(2, 7);
    head("Sag etwas", "Ganz auf diesem Mac. Gefragt wird nur nach dem Mikrofon.");
    page('<span class="text-ink-3">Gleich geht es los …</span>');
    say("Sprachmodell lädt · 41 % von 2,3 GB" + bar(41), 330);
    buttons("Zurück", "Überspringen");`,
  );
  await shot(page, "D-1-laedt");
  await at(page, "try");
  await draw(
    page,
    `${LIB} dots(2, 7);
    head("Sag etwas", "Ganz auf diesem Mac. Gefragt wird nur nach dem Mikrofon.");
    page("Test, eins, zwei. Das ging ja " + tail("schnell"));
    say(micButton("Hört zu") + " Nochmal klicken, wenn du fertig bist.", 430);
    buttons("Zurück", "Überspringen");`,
  );
  await shot(page, "D-2-spricht");
});

// ---- The whole flow, today and with A (Robin, 25.12.: "visualisiere mir
// bitte nochmal den kompletten alten und neuen Flow … nichts auslassen").

const FRESH_AI = {
  programs: [
    ["claude-desktop", "Claude Desktop", true],
    ["claude-code", "Claude Code", true],
    ["codex", "Codex", true],
    ["cursor", "Cursor", false],
  ].map(([id, name, installed]) => ({ id, name, installed, state: "off" })),
  reopen_claude: false,
};

/** Setup on `step` as a new user with Dictation, Meetings and typos sees it. */
const flow = (
  page: Page,
  step: string,
  o: {
    perms?: { mic: boolean; acc: boolean; scr: boolean };
    welcomeBack?: boolean;
    asked?: boolean;
    /** The speech model is still downloading (Try it's footer says so). */
    downloading?: boolean;
  } = {},
) =>
  open(page, {
    lang: "de",
    theme: "dark",
    machine: {
      os: "macos",
      arch: "aarch64",
      apple_silicon: true,
      chip: "Apple M1 Pro",
      logical_cores: 10,
      memory_bytes: 16 * GiB,
      gpus: [],
    },
    setup: {
      saved: {
        step,
        uses: all,
        systemSoundAsked: !!o.asked,
        welcomeBack: !!o.welcomeBack,
        ...(o.downloading ? { downloadId: "cohere-transcribe-2.0" } : {}),
      },
    },
    perms: o.perms ?? { mic: false, acc: false, scr: false },
    extra: {
      get_available_models: o.downloading
        ? MODELS.map((m: any) =>
            /cohere-transcribe-2.0-Q8/.test(m.id)
              ? { ...m, is_downloading: true, partial_size: 960 }
              : m,
          )
        : MODELS,
      summary_model_setup: {
        memory_bytes: 16 * GiB,
        builtin: "missing",
        download: null,
      },
      find_llm_clis: [],
      optin_setup_due: true,
      ai_programs: FRESH_AI,
    },
  });

const ready = async (page: Page) => {
  await page.locator("h1").first().waitFor();
  await page.waitForTimeout(700);
};

const ON = { mic: true, acc: true, scr: false };
const MIC_ONLY = { mic: true, acc: false, scr: false };

// macOS's own prompts, drawn over the window where they appear (their body
// is Sokki's Info.plist text, which macOS shows in English).
const MAC = `
  window.mac = (title, body, buttons) => {
    const shade = document.createElement("div");
    shade.style.cssText = "position:fixed;inset:0;background:rgba(0,0,0,.35);display:grid;place-items:center;z-index:50";
    const icon = '<img src="data:image/svg+xml;base64,' + window.APP_ICON + '" width="52" height="52" alt="">';
    shade.innerHTML = '<div style="width:260px;padding:18px 16px 14px;border-radius:12px;background:#2c2d31;border:1px solid rgba(255,255,255,.12);box-shadow:0 20px 50px rgba(0,0,0,.5);text-align:center;font-family:-apple-system,system-ui,sans-serif;color:#ececee">'
      + '<div style="width:52px;height:52px;margin:0 auto 10px">' + icon + '</div>'
      + '<div style="font-size:13px;font-weight:700;line-height:1.3">' + title + '</div>'
      + '<div style="font-size:11px;line-height:1.35;color:#c4c5ca;margin-top:6px">' + body + '</div>'
      + '<div style="display:flex;flex-direction:column;gap:6px;margin-top:14px">'
      + buttons.map((b, i) => '<div style="padding:5px 0;border-radius:6px;font-size:13px;' + (i === buttons.length - 1 ? 'background:#3478f6;color:#fff' : 'background:#4a4b50;color:#ececee') + '">' + b + '</div>').join("")
      + '</div><div style="margin-top:10px;font-size:10px;color:#8b8c92">macOS-Dialog (nachgezeichnet)</div></div>';
    document.body.appendChild(shade);
  };
  window.dropRows = () => {
    for (const name of ["Mikrofon", "Bedienungshilfen"]) {
      const t = qa("*").find((e) => e.children.length === 0 && e.textContent.trim() === name);
      let r = t;
      while (r.parentElement && !/Systemton/.test(r.parentElement.textContent)) r = r.parentElement;
      r.remove();
    }
    const f = qa("div").find((e) => e.children.length === 0 && /Erlaube alle drei/.test(e.textContent));
    if (f) f.textContent = "Erlaube den Systemton, um fortzufahren";
  };
  window.welcomeBack = () => {
    const bar = q('[role="img"][aria-label^="Schritt"]').parentElement;
    bar.insertAdjacentHTML("beforeend", '<div class="flex min-w-0 items-center gap-[8px] text-[13px] font-semibold text-moss"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="M8 12.5l2.7 2.7L16 9.5"/></svg><span class="truncate">Willkommen zurück. Es geht dort weiter, wo du aufgehört hast.</span></div>');
  };
`;
const DIALOG = {
  mic: [
    "„Sokki“ möchte auf das Mikrofon zugreifen.",
    "Request microphone access to transcribe audio locally",
    ["Nicht erlauben", "Erlauben"],
  ],
  acc: [
    "„Sokki“ möchte diesen Computer über die Bedienungshilfen steuern.",
    "Erteile dieser App in den Systemeinstellungen unter „Datenschutz &amp; Sicherheit“ Zugriff.",
    ["Ablehnen", "Systemeinstellungen öffnen"],
  ],
  sound: [
    "„Sokki“ möchte den Ton deines Macs aufnehmen.",
    "Record the sound from your speakers, such as a meeting in Slack or Google Meet, to transcribe it locally",
    ["Nicht erlauben", "Erlauben"],
  ],
  cal: [
    "„Sokki“ möchte auf deine Kalender zugreifen.",
    "See who is in your meetings, so Sokki can send them the notes when you turn that on.",
    ["Nicht erlauben", "Erlauben"],
  ],
} as const;
const dialog = (k: keyof typeof DIALOG) =>
  `mac(${JSON.stringify(DIALOG[k][0])}, ${JSON.stringify(DIALOG[k][1])}, ${JSON.stringify(DIALOG[k][2])});`;

const ICON = readFileSync("website/favicon.svg").toString("base64");

type Shot = [
  name: string,
  step: string,
  o: Parameters<typeof flow>[2],
  js: string,
];

// Today: What for → Permissions (3 macOS prompts, the Accessibility one
// relaunches Sokki) → Calendar → Models → Share → AI → Try it (waits for
// the download) → All set.
const TODAY: Shot[] = [
  ["alt-01-wofuer", "purpose", {}, ""],
  ["alt-02-erlaubnisse", "permissions", {}, ""],
  ["alt-03-mikrofon-dialog", "permissions", {}, dialog("mic")],
  [
    "alt-04-bedienungshilfen-dialog",
    "permissions",
    { perms: MIC_ONLY },
    dialog("acc"),
  ],
  [
    "alt-05-willkommen-zurueck",
    "permissions",
    { perms: ON, welcomeBack: true },
    "",
  ],
  [
    "alt-06-systemton-dialog",
    "permissions",
    { perms: ON, welcomeBack: true },
    dialog("sound"),
  ],
  ["alt-07-erlaubt", "permissions", { perms: ON, asked: true }, ""],
  ["alt-08-kalender", "calendar", { perms: ON, asked: true }, ""],
  [
    "alt-09-kalender-dialog",
    "calendar",
    { perms: ON, asked: true },
    dialog("cal"),
  ],
  ["alt-10-modelle", "model", { perms: ON, asked: true }, ""],
  ["alt-11-teilen", "share", { perms: ON, asked: true }, ""],
  ["alt-12-ki", "ai", { perms: ON, asked: true }, ""],
  [
    "alt-13-probieren-laedt",
    "try",
    { perms: ON, asked: true, downloading: true },
    "",
  ],
  ["alt-14-probieren", "try", { perms: ON, asked: true }, ""],
  ["alt-15-fertig", "done", { perms: ON, asked: true }, ""],
];

const HOER = `head("Hör mal, wie Sokki schreibt", "Ein Beispiel, ganz auf diesem Mac. Noch keine Erlaubnis nötig."); q(".try-note-title").textContent = "Beispiel";`;
const DU = `head("Jetzt du", "Klick aufs Mikrofon und sprich. macOS fragt einmal nach dem Mikrofon.");`;

// With A: What for → Models → Share → Try it (the clip, then your own
// words with a click, then Accessibility and the shortcut) → Permissions
// for meetings → Calendar → AI → All set. Eight screens, as today.
const NEW: Shot[] = [
  ["neu-01-wofuer", "purpose", {}, "dots(0, 8);"],
  ["neu-02-modelle", "model", {}, "dots(1, 8);"],
  ["neu-03-teilen", "share", {}, "dots(2, 8);"],
  [
    "neu-04-beispiel-laedt",
    "try",
    { downloading: true },
    `dots(3, 8); ${HOER}
    page('<span class="text-ink-3">Gleich geht es los …</span>');
    say("Sobald das Sprachmodell da ist, schreibt Sokki hier ein Beispiel mit.", 360);`,
  ],
  [
    "neu-05-beispiel-laeuft",
    "try",
    {},
    `dots(3, 8); ${HOER}
    page("${CLIP_DE_DONE}" + tail("${CLIP_DE_TAIL}"));
    say('<span style="display:inline-flex;align-items:center;gap:8px">' + PLAY + " Beispiel läuft · 0:06 von 0:11</span>", 300);
    buttons("Zurück", "Selbst probieren", true);`,
  ],
  [
    "neu-06-jetzt-du",
    "try",
    {},
    `dots(3, 8); ${DU} page("");
    say(micButton("Klick und sprich") + " Nochmal klicken, wenn du fertig bist.", 470);
    buttons("Zurück", "Überspringen");`,
  ],
  [
    "neu-07-mikrofon-dialog",
    "try",
    {},
    `dots(3, 8); ${DU} page("");
    say(micButton("Klick und sprich") + " Nochmal klicken, wenn du fertig bist.", 470);
    buttons("Zurück", "Überspringen"); ${dialog("mic")}`,
  ],
  [
    "neu-08-hoert-zu",
    "try",
    { perms: MIC_ONLY },
    `dots(3, 8); ${DU}
    page("Test, eins, zwei. Das ging ja " + tail("schnell"));
    say(micButton("Hört zu") + " Nochmal klicken, wenn du fertig bist.", 430);
    buttons("Zurück", "Überspringen");`,
  ],
  [
    "neu-09-geklappt",
    "try",
    { perms: MIC_ONLY },
    `dots(3, 8); ${DU}
    page("Test, eins, zwei. Das ging ja schnell, und alles bleibt auf meinem Mac.");
    say("Klappt! Damit Sokki in jeder App schreibt, braucht es die Bedienungshilfen.", 450);
    buttons("Zurück", "Bedienungshilfen erlauben", true);`,
  ],
  [
    "neu-10-bedienungshilfen-dialog",
    "try",
    { perms: MIC_ONLY },
    `dots(3, 8); ${DU}
    page("Test, eins, zwei. Das ging ja schnell, und alles bleibt auf meinem Mac.");
    say("Klappt! Damit Sokki in jeder App schreibt, braucht es die Bedienungshilfen.", 450);
    buttons("Zurück", "Bedienungshilfen erlauben", true); ${dialog("acc")}`,
  ],
  ["neu-11-kuerzel", "try", { perms: ON }, "dots(3, 8); welcomeBack();"],
  [
    "neu-12-meeting-erlaubnisse",
    "permissions",
    { perms: ON },
    `dots(4, 8);
    head("Noch eins für Meetings", "Mikrofon und Bedienungshilfen hast du schon erlaubt.");
    dropRows();`,
  ],
  [
    "neu-13-systemton-dialog",
    "permissions",
    { perms: ON },
    `dots(4, 8);
    head("Noch eins für Meetings", "Mikrofon und Bedienungshilfen hast du schon erlaubt.");
    dropRows();
    ${dialog("sound")}`,
  ],
  ["neu-14-kalender", "calendar", { perms: ON, asked: true }, "dots(5, 8);"],
  [
    "neu-15-kalender-dialog",
    "calendar",
    { perms: ON, asked: true },
    `dots(5, 8); ${dialog("cal")}`,
  ],
  ["neu-16-ki", "ai", { perms: ON, asked: true }, "dots(6, 8);"],
  ["neu-17-fertig", "done", { perms: ON, asked: true }, "dots(7, 8);"],
];

for (const [name, step, o, js] of [...TODAY, ...NEW]) {
  test(`flow ${name}`, async ({ page }) => {
    await flow(page, step, o);
    await ready(page);
    if (o?.downloading)
      await page.evaluate(() => {
        const id =
          "handy-computer/cohere-transcribe-2.0-gguf/cohere-transcribe-2.0-Q8_0.gguf";
        const p = {
          model_id: id,
          downloaded: 960e6,
          total: 2352e6,
          percentage: 41,
          bytes_per_sec: 13.4e6,
        };
        (window as any).__emit("model-download-progress", p);
      });
    await page.evaluate((i) => ((window as any).APP_ICON = i), ICON);
    if (js) await draw(page, LIB + MAC + js);
    await shot(page, name);
  });
}
