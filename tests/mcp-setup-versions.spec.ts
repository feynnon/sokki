import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Four ways to connect Sokki to the person's AI programs (`sokki mcp`,
// docs/research/mcp-server-2026-12.md). Design exploration, not a
// regression test: the real pages with the proposals drawn into them.
// Runs only with DESIGN=1.
const OUT = process.env.SHOT_DIR ?? "test-results/mcp-setup-versions";
test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");
const de = { lang: "de", theme: "dark" } as const;
test.use({ deviceScaleFactor: 2 });

const LOCK = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none;margin-top:2px"><rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>`;
const SPARK = `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" class="shrink-0"><path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path d="M19 16v4M17 18h4"/></svg>`;
const LEAVES = `Was ein Programm aus Sokki liest (Transkripte, Notizen, Diktate, Namen, Adressen), geht mit dem Gespräch an seinen Anbieter: Anthropic, OpenAI oder Cursor. Sokki selbst sendet nichts. Die Programme können nur lesen.`;

const leaves = (extra = "") =>
  `<p class="flex gap-2 text-[12.5px] leading-[18px] text-ink-2 ${extra}">${LOCK}<span>${LEAVES}</span></p>`;
const toggle = (on: boolean, disabled = false) =>
  `<label class="flex items-center cursor-pointer"><input type="checkbox" class="sr-only peer" ${on ? "checked" : ""} ${disabled ? "disabled" : ""}><div class="relative w-11 h-6 bg-line rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:start-[2px] after:bg-white after:border-line-strong after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-background-ui peer-disabled:opacity-50"></div></label>`;
const quiet = (t: string) =>
  `<span class="h-7 px-2.5 inline-flex items-center rounded-[8px] text-[12.5px] font-medium bg-wash border border-line whitespace-nowrap">${t}</span>`;
const primary = (t: string) =>
  `<span class="h-8 px-3.5 inline-flex items-center rounded-[8px] text-[13px] font-medium text-white bg-background-ui whitespace-nowrap">${t}</span>`;
const row = (title: string, sub: string, control: string, dim = false) =>
  `<div class="flex items-center justify-between gap-8 min-h-[60px] px-4 py-3" style="${dim ? "opacity:.55" : ""}"><div class="min-w-0 flex-1"><h3 class="text-[14px] font-medium leading-5">${title}</h3><p class="text-[12.5px] leading-[18px] text-ink-3 mt-0.5">${sub}</p></div><div class="flex shrink-0 items-center justify-end gap-3">${control}</div></div>`;
const group = (title: string, sub: string, rows: string[]) =>
  `<section class="space-y-2" data-mcp><div class="px-1"><h2 class="text-[13px] font-semibold text-ink-2">${title}</h2>${sub ? `<p class="text-xs text-ink-3 mt-0.5">${sub}</p>` : ""}</div><div class="vb-card"><div class="divide-y divide-line">${rows.join("")}</div></div></section>`;

async function app(page: Page, section: string) {
  await page.setViewportSize({ width: 1120, height: 760 });
  await open(page, { ...de, section });
  await page.waitForTimeout(600);
}
const shot = (page: Page, name: string) =>
  page.screenshot({ path: `${OUT}/${name}.png` });

test("A Gruppe in den Einstellungen", async ({ page }) => {
  await app(page, "settings");
  const html = group(
    "KI-Programme",
    "Frag Claude, Codex oder Cursor nach deinen Meetings, Aufgaben und Diktaten. Die Antworten zitieren das Transkript.",
    [
      row(
        "Claude Desktop",
        "Verbunden. Gilt, sobald Claude neu geöffnet ist.",
        quiet("Claude neu öffnen") + toggle(true),
      ),
      row("Claude Code", "Verbunden. Neue Sitzungen haben es.", toggle(true)),
      row(
        "Codex",
        "Auch in der ChatGPT-App und in der IDE-Erweiterung.",
        toggle(false),
      ),
      row("Cursor", "Nicht auf diesem Mac.", toggle(false, true), true),
      `<div class="px-4 py-3">${leaves()}</div>`,
    ],
  );
  await page.evaluate((html) => {
    const h = [...document.querySelectorAll("h2")].find(
      (x) => x.textContent === "Entwicklermodus",
    )!;
    const sec = h.closest("section")!;
    sec.insertAdjacentHTML("beforebegin", html);
    const mine = document.querySelector("[data-mcp]") as HTMLElement;
    mine.scrollIntoView({ block: "center" });
  }, html);
  await page.waitForTimeout(300);
  await shot(page, "A-einstellungen");
});

test("B Karten auf der Workflows-Seite", async ({ page }) => {
  await app(page, "workflows");
  const rows = [
    [
      "Claude Desktop liest Sokki",
      "Meetings, Aufgaben, Diktate, mit Zitat · geht an Anthropic",
      true,
      quiet("Claude neu öffnen"),
    ],
    [
      "Claude Code liest Sokki",
      "in jeder neuen Sitzung · geht an Anthropic",
      true,
      "",
    ],
    [
      "Codex und die ChatGPT-App lesen Sokki",
      "nur lesen · geht an OpenAI",
      false,
      "",
    ],
  ];
  const html = rows
    .map(
      ([title, sub, on, extra], i) =>
        `<div class="grid grid-cols-[22px_1fr] gap-3"><div class="flex flex-col items-center pt-6"><span class="size-[11px] rounded-full shrink-0" style="${on ? "background:#8ab4ff" : "border:2px solid #7d828c"}"></span>${i < rows.length - 1 ? '<span class="w-px flex-1 bg-line mt-2"></span>' : ""}</div><div class="vb-card flex items-center gap-3 min-h-[64px] px-3 py-2.5 mb-2 border border-line"><span class="size-7 grid place-items-center rounded-lg bg-wash text-ink-2">${SPARK}</span><div class="flex-1 min-w-0"><p class="text-[13.5px] font-medium">${title}</p><p class="text-[12.5px] text-ink-3 mt-0.5">${sub}</p></div>${extra}${toggle(Boolean(on))}</div></div>`,
    )
    .join("");
  await page.evaluate(
    ([html, note]) => {
      const intro =
        document.querySelector("h1")!.parentElement!.nextElementSibling!;
      const head = (intro.nextElementSibling as HTMLElement).cloneNode(
        true,
      ) as HTMLElement;
      head.textContent = "Wenn du deine KI fragst";
      intro.insertAdjacentHTML("afterend", html + note);
      intro.after(head);
    },
    [html, leaves("ps-[34px] pb-1")],
  );
  await page.waitForTimeout(300);
  await shot(page, "B-workflows");
});

test("C eigene Seite Deine KI", async ({ page }) => {
  await app(page, "workflows");
  const prog = (name: string, sub: string, control: string, dim = false) =>
    `<div class="vb-card p-3.5 flex flex-col gap-2.5" style="${dim ? "opacity:.55" : ""}"><div><p class="text-[14px] font-medium">${name}</p><p class="text-[12.5px] text-ink-3 mt-0.5">${sub}</p></div><div class="flex items-center gap-2 min-h-8">${control}</div></div>`;
  const done = (t: string) =>
    `<span class="text-[12.5px] font-medium text-emerald-400">✓ ${t}</span>`;
  const read = (who: string, what: string, when: string) =>
    `<div class="flex items-center gap-3 px-4 py-2.5 text-[13px]"><span class="w-[110px] shrink-0 font-medium">${who}</span><span class="flex-1 min-w-0 truncate text-ink-2">${what}</span><span class="text-ink-3 text-[12px]">${when}</span></div>`;
  const html = `<header class="px-1"><h1 class="font-display text-title font-[650] leading-[1.15] tracking-[-0.015em]">Deine KI</h1><p class="mt-1 max-w-[60ch] text-body text-ink-2">Claude, Codex und Cursor lesen deine Meetings, Aufgaben und Diktate. Jede Antwort zitiert die Stelle im Transkript.</p></header>
  <div class="grid grid-cols-2 gap-3 -mt-2">${prog("Claude Desktop", "Anthropic", done("Verbunden") + quiet("Claude neu öffnen"))}${prog("Claude Code", "Anthropic", done("Verbunden") + quiet("Trennen"))}${prog("Codex", "OpenAI · auch die ChatGPT-App", primary("Verbinden"))}${prog("Cursor", "Nicht auf diesem Mac", "", true)}</div>
  ${leaves("px-1 -mt-3")}
  ${group("Zuletzt gelesen", "", [read("Claude Code", "„Was habe ich Lea zugesagt?“ · 3 Stellen", "vor 4 Min."), read("Claude Desktop", "Wochenplanung Produkt · Transkript", "gestern")])}`;
  await page.evaluate(
    ([html, icon]) => {
      const col = document.querySelector("h1")!.parentElement!
        .parentElement as HTMLElement;
      col.className += " flex flex-col gap-6";
      col.innerHTML = html;
      const nav = [...document.querySelectorAll("button")].find(
        (b) => b.textContent?.trim() === "Workflows",
      )!;
      const mine = nav.cloneNode(true) as HTMLElement;
      mine.querySelector("svg")!.outerHTML = icon;
      mine.querySelector("span")!.textContent = "Deine KI";
      const plain = (
        [...document.querySelectorAll("button")].find(
          (b) => b.textContent?.trim() === "Coach",
        ) as HTMLElement
      ).className;
      nav.className = plain;
      nav.after(mine);
    },
    [html, SPARK],
  );
  await page.waitForTimeout(300);
  await shot(page, "C-eigene-seite");
});

test("D Angebot auf der Suchseite", async ({ page }) => {
  await app(page, "search");
  const offer = `<div data-mcp class="vb-card p-4 flex flex-col gap-3 border border-line-strong"><div class="flex items-start gap-3"><span class="size-8 grid place-items-center rounded-lg bg-wash text-ink-2">${SPARK}</span><div class="flex-1"><p class="text-[15px] font-semibold">Frag deine KI nach deinen Meetings</p><p class="text-[13px] text-ink-2 mt-0.5">Auf diesem Mac: Claude Desktop, Claude Code und Codex. Ein Klick, und sie lesen Meetings, Aufgaben und Diktate und zitieren die Stelle.</p></div><span class="text-ink-3 text-[16px] leading-none">×</span></div>${leaves()}<div class="flex items-center gap-2">${primary("Alle drei verbinden")}${quiet("Einzeln wählen")}</div></div>`;
  const place = (html: string) =>
    page.evaluate((html) => {
      document.querySelector("[data-mcp]")?.remove();
      const input = document.querySelector("input")!;
      let box: HTMLElement = input;
      while (box.parentElement && !box.parentElement.querySelector("h1"))
        box = box.parentElement;
      box.insertAdjacentHTML("afterend", html);
    }, html);
  await place(offer);
  await page.waitForTimeout(300);
  await shot(page, "D-suche");
  await place(
    `<div data-mcp class="vb-card px-4 py-3 flex items-center gap-3"><span class="text-emerald-400 text-[14px]">✓</span><p class="flex-1 text-[13px]">Claude Desktop, Claude Code und Codex lesen jetzt Sokki. <span class="text-ink-3">Ändern unter Einstellungen › KI-Programme.</span></p>${quiet("Claude neu öffnen")}</div>`,
  );
  await page.waitForTimeout(300);
  await shot(page, "D-suche-danach");
});
