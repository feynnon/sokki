import { test, type Page } from "@playwright/test";
import { catalog } from "@handy-computer/models";
import { open } from "./fake-app";

// Four ways for setup to offer Sokki to the person's AI programs
// (`sokki mcp`, docs/research/mcp-server-2026-12.md). Design exploration,
// not a regression test: the real setup screens with the proposals drawn
// into them, made-up data. Runs only with DESIGN=1.
const OUT = process.env.SHOT_DIR ?? "test-results/mcp-onboarding-versions";
test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");
test.use({ deviceScaleFactor: 2, viewport: { width: 1120, height: 760 } });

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

async function at(page: Page, step: string) {
  await open(page, {
    lang: "de",
    theme: "dark",
    setup: {
      saved: {
        step,
        uses: {
          dictation: true,
          meetings: true,
          autocorrect: true,
          workflows: false,
        },
        systemSoundAsked: step !== "purpose",
      },
    },
    perms: { mic: true, acc: true, scr: false },
    extra: {
      get_available_models: MODELS,
      summary_model_setup: {
        memory_bytes: 16 * 2 ** 30,
        builtin: "missing",
        download: null,
      },
      find_llm_clis: [
        {
          provider: "claude_cli",
          path: "/opt/homebrew/bin/claude",
          logged_in: true,
        },
      ],
    },
  });
  await page.waitForTimeout(900);
}
const shot = async (page: Page, name: string) => {
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${OUT}/${name}.png` });
};

// What is said under the offer in every version.
const GOES =
  "Was sie aus Sokki lesen, geht an Anthropic bzw. OpenAI. Sie können nur lesen. Gilt ab ihrer nächsten Sitzung.";
const PROGRAMS = ["Claude", "Claude Code", "Codex"];
const CHECK = `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>`;
const tick = (size = 18) =>
  `<span style="display:grid;place-items:center;flex:none;width:${size}px;height:${size}px;border-radius:99px;background:#8ab4ff;color:#16171a">${CHECK}</span>`;
const toggle = `<span class="bg-background-ui" style="position:relative;flex:none;width:44px;height:24px;border-radius:99px;display:block"><span style="position:absolute;top:2px;left:22px;width:20px;height:20px;border-radius:99px;background:#fff"></span></span>`;

/** The offer's rows as one panel; `control` sits at the end of each. */
const rows = (items: [string, string][], control: string) =>
  `<div class="rounded-panel border-[1.5px] border-line bg-background">${items
    .map(
      ([name, line], i) =>
        `<div class="${i ? "border-t border-line" : ""}" style="display:flex;align-items:center;gap:16px;padding:11px 20px;text-align:start"><span style="min-width:0;flex:1"><span class="text-small font-semibold text-text" style="display:block">${name}</span><span class="text-small text-ink-3" style="display:block">${line}</span></span>${control}</div>`,
    )
    .join("")}</div>`;

test("A ein Block auf dem Modelle-Bildschirm", async ({ page }) => {
  await at(page, "model");
  await page.evaluate(
    ({ programs, tick }) => {
      const later = [...document.querySelectorAll("button")].find((b) =>
        b.textContent?.includes("Notizen später"),
      )!;
      const column = later.parentElement!;
      // The empty room kept for the consent line moves below the link.
      (later.previousElementSibling as HTMLElement).style.display = "none";
      later.style.marginTop = "8px";
      const label = [...column.children].filter(
        (c) => c.textContent?.trim() === "Meeting-Notizen",
      )[0] as HTMLElement;
      const head = label.cloneNode(true) as HTMLElement;
      head.textContent = "Deine KI-Programme";
      head.style.marginTop = "16px";
      column.append(head);
      column.insertAdjacentHTML(
        "beforeend",
        `<div style="display:flex;gap:10px">${programs
          .map(
            (n) =>
              `<span class="rounded-panel border-[1.5px] border-line bg-background" style="flex:1;display:flex;align-items:center;justify-content:space-between;padding:10px 14px"><span class="text-small font-semibold text-text">${n}</span>${tick}</span>`,
          )
          .join(
            "",
          )}</div><p class="text-small text-ink-2" style="margin:8px 0 0;text-align:start;line-height:1.45">Sie dürfen deine Meetings und Diktate lesen. Das geht dann an Anthropic bzw. OpenAI.</p>`,
      );
    },
    { programs: PROGRAMS, tick: tick() },
  );
  await shot(page, "A-modelle");
});

test("B ein eigener Schritt", async ({ page }) => {
  await at(page, "model");
  await page.evaluate(
    ({ panel, goes }) => {
      const h1 = document.querySelector("h1")!;
      h1.textContent = "Frag deine KI nach deinen Meetings";
      (h1.nextElementSibling as HTMLElement).textContent =
        "„Was habe ich Anna letzte Woche zugesagt?“ Die Antwort zitiert das Transkript.";
      const later = [...document.querySelectorAll("button")].find((b) =>
        b.textContent?.includes("Notizen später"),
      )!;
      later.parentElement!.innerHTML = `${panel}<p class="text-small text-ink-2" style="margin:12px 0 0;text-align:start;line-height:1.45">${goes}</p>`;
      const go = [...document.querySelectorAll("button")].find((b) =>
        b.textContent?.includes("herunterladen"),
      )!;
      go.textContent = "Verbinden";
      const foot = [...document.querySelectorAll("span,p,div")].find(
        (e) => !e.children.length && e.textContent?.startsWith("Wird herunter"),
      );
      if (foot) foot.textContent = "Ohne Häkchen bleibt alles, wie es ist";
    },
    {
      panel: rows(
        [
          ["Claude", "Die App auf diesem Mac"],
          ["Claude Code", "Im Terminal und in der IDE"],
          ["Codex", "Auch in der ChatGPT-App"],
        ],
        toggle,
      ),
      goes: GOES,
    },
  );
  await shot(page, "B-eigener-schritt");
});

test("C eine fünfte Karte bei „Wofür“", async ({ page }) => {
  await at(page, "purpose");
  await page.evaluate(
    ({ tick }) => {
      const card = [...document.querySelectorAll("button")].find((b) =>
        b.textContent?.startsWith("Diktieren"),
      )!;
      const grid = card.parentElement!;
      const wide = document.createElement("div");
      wide.className = card.className;
      wide.style.cssText =
        "grid-column:1/-1;display:flex;flex-direction:row;align-items:center;gap:12px;padding:0 16px;min-height:0;height:48px";
      wide.innerHTML = `<span style="flex:1;min-width:0;display:flex;align-items:baseline;gap:10px;white-space:nowrap;text-align:start"><span class="font-semibold text-text">Deine KI fragt deine Meetings</span><span class="text-small text-ink-3">Claude, Codex · geht an deren Anbieter</span></span>${tick}`;
      grid.append(wide);
      const next = [...document.querySelectorAll("button")].find(
        (b) => b.textContent?.trim() === "Weiter",
      )!;
      next.style.transform = "translateY(40px)";
      const h1 = document.querySelector("h1")!;
      let page = h1.parentElement!;
      while (!page.contains(grid)) page = page.parentElement!;
      page.style.transform = "translateY(-14px)";
    },
    { tick: tick(22) },
  );
  await shot(page, "C-wofuer");
});

test("D ein Angebot auf „Alles bereit“", async ({ page }) => {
  await at(page, "done");
  await page.evaluate(
    ({ goes }) => {
      const title = [...document.querySelectorAll("*")].find(
        (e) => !e.children.length && e.textContent === "Pläne fürs Wochenende",
      )!;
      // The practice note's window makes room for a question to the AI.
      let win = title.parentElement!;
      while (!win.textContent?.includes("Notizen")) win = win.parentElement!;
      win.innerHTML = `<div style="display:flex;flex-direction:column;justify-content:space-between;height:100%;padding:16px 18px;text-align:start"><div style="display:flex;flex-direction:column;gap:10px"><span class="text-small font-semibold text-ink-2">Claude</span><span class="bg-wash text-text text-small" style="align-self:flex-end;border-radius:12px;padding:8px 12px">Was habe ich Anna zugesagt?</span><span class="text-small text-ink-2" style="line-height:1.45">Den Entwurf bis Freitag. <span class="text-accent-ink">Meeting vom Dienstag, 14:05</span></span></div><div style="display:flex;flex-direction:column;gap:8px"><span class="bg-background-ui text-small font-semibold" style="display:block;text-align:center;border-radius:9px;padding:9px;color:#fff">Alle drei verbinden</span><span class="text-ink-3" style="font-size:11.5px;line-height:1.4">${goes}</span></div></div>`;
    },
    { goes: GOES },
  );
  await shot(page, "D-alles-bereit");
});
