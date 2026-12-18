import { test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { open } from "./fake-app";

// Names checked on the web while the summary is written (Robin, 18.12.2026):
// four versions of (1) the corrected names under the summary, easy to undo,
// and (2) where the learned confusions show. Design exploration, not a
// regression test. The real app (fake app) with only the feature added.
// Made-up meeting by default; NAMECHECK_DATA=<json> swaps in another one
// (Robin's real meetings for the private boards, never committed).
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/name-check-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/name-check-versions";
test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

type Fix = {
  heard: string;
  name: string;
  kind: string;
  searched: boolean;
  summary: number;
  transcript: number;
};
type Data = {
  title: string;
  app: string;
  minutes: number;
  speakers: string[];
  summary: string;
  transcript: string;
  fixes: Fix[];
  /** Confusions learned earlier, from other meetings. */
  learned: { heard: string; word: string; meeting: string; days: number }[];
};

const MADE_UP: Data = {
  title: "Serverumzug und Zahlungen",
  app: "Zoom",
  minutes: 34,
  speakers: ["Du", "Jonas"],
  summary: [
    "**TL;DR:** Die Server ziehen bis Ende Januar von Hetzner weg; Zahlungen bleiben bei Stripe, der DATEV-Export muss bis 15. Januar laufen.",
    "",
    "- Die Server sollen bis Ende Januar von Hetzner wegziehen, weil die Preise in Falkenstein steigen.",
    "- Kubernetes ist zu groß; im Gespräch sind Coolify oder Docker Compose.",
    "- Für Zahlungen bleibt das Team bei Stripe, ein Wechsel zu Mollie lohnt sich nicht.",
    "- Der Export nach DATEV muss bis 15. Januar laufen.",
    "- Jonas vergleicht bis Freitag Mistral und Llama; die Datenbank wandert zu Supabase.",
  ].join("\n"),
  transcript: [
    "[00:00] Du: Also, wir müssen die Server bis Ende Januar von Hetzna wegziehen.",
    "[00:09] Jonas: Ich hab mir Kuber Nettis angeschaut, das ist zu viel. Eher Kuhlifei.",
    "[00:21] Du: Und für die Zahlungen bleiben wir bei Streib, oder?",
    "[00:30] Jonas: Genau. Die Buchhaltung will den Export nach Date F, bis 15. Januar.",
    "[00:44] Du: Und wir testen Mistrall gegen Llama.",
    "[00:51] Jonas: Ich mach den Vergleich bis Freitag. Die Datenbank wandert zu Suppa Base.",
  ].join("\n"),
  fixes: [
    { heard: "Hetzna", name: "Hetzner", kind: "Firma", searched: false, summary: 2, transcript: 1 },
    { heard: "Kuhlifei", name: "Coolify", kind: "Produkt", searched: true, summary: 1, transcript: 1 },
    { heard: "Streib", name: "Stripe", kind: "Firma", searched: false, summary: 2, transcript: 1 },
    { heard: "Date F", name: "DATEV", kind: "Firma", searched: false, summary: 2, transcript: 1 },
    { heard: "Suppa Base", name: "Supabase", kind: "Produkt", searched: true, summary: 1, transcript: 1 },
  ],
  learned: [
    { heard: "Mistrall", word: "Mistral", meeting: "KI-Anbieter vergleichen", days: 6 },
    { heard: "Fassel", word: "Vercel", meeting: "Deployment-Planung", days: 12 },
  ],
};

const D: Data = process.env.NAMECHECK_DATA
  ? JSON.parse(readFileSync(process.env.NAMECHECK_DATA, "utf8"))
  : MADE_UP;

const rec = (id: string, title: string, minutes: number, app: string) => ({
  id,
  started_at: new Date(Date.now() - 3600000).toISOString(),
  duration_s: minutes * 60,
  status: { kind: "done" },
  tracks: ["mic.flac", "system.flac"],
  source_app: app,
  title,
  note_path: `/tmp/sokki-notes/${id}.md`,
  speakers: D.speakers,
  warnings: [],
  summary_missing: null,
  summary_model: "claude_cli|sonnet",
  audio_deleted: false,
  online: true,
});

/** Applies undone fixes: the summary shows the heard form again. */
const summaryWith = (undone: string[]) =>
  D.fixes.reduce(
    (s, f) => (undone.includes(f.name) ? s.split(f.name).join(f.heard) : s),
    D.summary,
  );

async function meeting(page: Page, summary = D.summary) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    extra: {
      list_meetings: [rec("n1", D.title, D.minutes, D.app)],
      get_meeting_note: { summary, transcript: D.transcript, combined: "", cites: [] },
      find_llm_clis: [{ provider: "claude_cli", path: "/x/claude", logged_in: true }],
    },
    meetingSettings: { summary_enabled: true, llm_provider: "claude_cli", cli_model: "sonnet" },
  });
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
  await page.locator("[data-fix-part=summary]").waitFor();
}

/** Puts `html` under the summary (above the model line). */
async function under(page: Page, html: string) {
  await page.evaluate((html) => {
    const box = document.querySelector("[data-fix-part=summary]")!;
    const line = box.querySelector("[data-notes-model]");
    const el = document.createElement("div");
    el.innerHTML = html;
    if (line) line.before(el);
    else box.append(el);
  }, html);
}

/** Wraps each corrected name in the summary with `wrap(name)`. */
async function markInSummary(page: Page, names: string[], style: string) {
  await page.evaluate(
    ({ names, style }) => {
      const box = document.querySelector("[data-fix-part=summary]")!;
      const w = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
      const nodes: Text[] = [];
      while (w.nextNode()) nodes.push(w.currentNode as Text);
      for (const n of nodes) {
        let html = n.data.replace(/&/g, "&amp;").replace(/</g, "&lt;");
        let hit = false;
        for (const name of names) {
          if (html.includes(name)) {
            hit = true;
            html = html.split(name).join(`<span style="${style}">${name}</span>`);
          }
        }
        if (hit) {
          const s = document.createElement("span");
          s.innerHTML = html;
          n.replaceWith(s);
        }
      }
    },
    { names, style },
  );
}

/** The whole window, grown so nothing scrolls (a long summary shows all). */
async function shot(page: Page, name: string) {
  await page.waitForTimeout(250);
  const more = await page.evaluate(() => {
    let m = 0;
    for (const el of Array.from(document.querySelectorAll<HTMLElement>("*"))) {
      if (/(auto|scroll)/.test(getComputedStyle(el).overflowY))
        m = Math.max(m, el.scrollHeight - el.clientHeight);
    }
    return m;
  });
  if (more > 0) {
    const v = page.viewportSize()!;
    await page.setViewportSize({ width: v.width, height: v.height + more });
    await page.waitForTimeout(150);
  }
  await page.screenshot({ path: `${OUT}/${name}.png` });
}

const V = "var(--color-";
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
const undoIcon = `<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h6.5a3 3 0 0 1 0 6H8"/><path d="M6.5 4.5 4 7l2.5 2.5"/></svg>`;
const globe = `<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2 2 2 10 0 12M8 2c-2 2-2 10 0 12"/></svg>`;
const old = (s: string) =>
  `<span style="color:${V}ink-3);text-decoration:line-through;text-decoration-color:color-mix(in srgb, ${V}ink-3) 70%, transparent)">${esc(s)}</span>`;
const total = (f: Fix) => f.summary + f.transcript;
const searchedNote = D.fixes.some((f) => f.searched)
  ? "im Web geprüft"
  : "geprüft";

// ── A · Leiste mit Namen unter der Zusammenfassung ────────────────────
const chipA = (f: Fix, undone: boolean) =>
  undone
    ? `<span style="display:inline-flex;align-items:center;gap:6px;height:26px;padding:0 4px 0 10px;border-radius:13px;border:1px dashed ${V}line-strong);font-size:12.5px;color:${V}ink-3)">${esc(f.heard)} <span style="opacity:.6">bleibt</span><button style="all:unset;cursor:pointer;padding:0 6px;color:${V}logo-primary)">Doch ${esc(f.name)}</button></span>`
    : `<span style="display:inline-flex;align-items:center;gap:6px;height:26px;padding:0 3px 0 10px;border-radius:13px;background:${V}wash);border:1px solid ${V}line);font-size:12.5px">${old(f.heard)}<span style="color:${V}ink-3)">→</span><b style="font-weight:500">${esc(f.name)}</b><button title="Rückgängig" style="all:unset;cursor:pointer;display:grid;place-items:center;width:20px;height:20px;border-radius:10px;color:${V}ink-3)">${undoIcon}</button></span>`;
const barA = (undone: string[]) => {
  const left = D.fixes.filter((f) => !undone.includes(f.name)).length;
  return `<div style="margin-top:18px;padding:12px 14px;border-radius:9px;background:color-mix(in srgb, ${V}wash) 60%, transparent);border:1px solid ${V}line)" data-name-check>
  <div style="display:flex;align-items:center;gap:8px;font-size:12.5px;color:${V}ink-2);margin-bottom:9px">${globe}<span>${left} ${left === 1 ? "Name" : "Namen"} ${searchedNote} und korrigiert, in Zusammenfassung und Transkript</span><button style="all:unset;cursor:pointer;margin-left:auto;color:${V}ink-3)">Alle rückgängig</button></div>
  <div style="display:flex;flex-wrap:wrap;gap:6px">${D.fixes.map((f) => chipA(f, undone.includes(f.name))).join("")}</div>
  <div style="margin-top:9px;font-size:12px;color:${V}ink-3)">Sokki schreibt sie ab jetzt gleich richtig. <span style="color:${V}logo-primary)">Wörterbuch ›</span></div>
</div>`;
};

test("A · Leiste mit Namen unter der Zusammenfassung (Empfehlung)", async ({ page }) => {
  await meeting(page);
  await under(page, barA([]));
  await shot(page, "a-1-korrigiert");
  const one = D.fixes[1] ?? D.fixes[0];
  await meeting(page, summaryWith([one.name]));
  await under(page, barA([one.name]));
  await shot(page, "a-2-einer-zurueck");
  await vocab(page, "a");
  await shot(page, "a-3-woerterbuch");
});

// ── B · Im Text markiert, Hover zeigt das Original ───────────────────
// ── A2 · Robin 18.12.: A, but the fixes simply apply; the list is only
// there to take one back. Quiet: no box, muted chips, ↺ on hover.
const chipA2 = (f: Fix, state: "" | "hover" | "undone") =>
  state === "undone"
    ? `<span style="display:inline-flex;align-items:center;gap:6px;height:24px;padding:0 4px 0 9px;border-radius:12px;border:1px dashed ${V}line-strong);font-size:12px;color:${V}ink-3)">${esc(f.heard)} bleibt<button style="all:unset;cursor:pointer;padding:0 6px;color:${V}logo-primary)">Doch ${esc(f.name)}</button></span>`
    : `<span style="position:relative;display:inline-flex;align-items:center;gap:5px;height:24px;padding:0 ${state ? 3 : 9}px 0 9px;border-radius:12px;font-size:12px;color:${state ? `${V}text)` : `${V}ink-2)`};background:${state ? `${V}wash)` : "transparent"};border:1px solid ${state ? `${V}line-strong)` : `${V}line)`}">${esc(f.name)}<span style="color:${V}ink-3)">· war ${esc(f.heard)}</span>${state ? `<button style="all:unset;cursor:pointer;display:grid;place-items:center;width:18px;height:18px;border-radius:9px;color:${V}text)">${undoIcon}</button><span style="position:absolute;left:0;top:30px;z-index:5;width:280px;padding:9px 11px;border-radius:9px;background:var(--color-surface, #232428);border:1px solid ${V}line-strong);box-shadow:0 8px 24px rgba(0,0,0,.35);font-size:12px;line-height:1.45;color:${V}ink-2);white-space:normal">Zurücknehmen: wieder „${esc(f.heard)}“ in Zusammenfassung und Transkript (${total(f)} Stellen). Sokki lernt die Verwechslung dann nicht.</span>` : ""}</span>`;
const barA2 = (state: Record<string, "" | "hover" | "undone">) => {
  const left = D.fixes.filter((f) => state[f.name] !== "undone").length;
  return `<div style="margin-top:16px;display:flex;flex-direction:column;gap:7px" data-name-check>
  <div style="display:flex;align-items:center;gap:7px;font-size:12px;color:${V}ink-3)">${globe}<span>${left} ${left === 1 ? "Name" : "Namen"} automatisch korrigiert, auch im Transkript</span><button style="all:unset;cursor:pointer;margin-left:auto">Alle zurücknehmen</button></div>
  <div style="display:flex;flex-wrap:wrap;gap:5px">${D.fixes.map((f) => chipA2(f, state[f.name] ?? "")).join("")}</div>
</div>`;
};

test("A2 · korrigiert einfach, die Liste ist nur zum Zurücknehmen", async ({ page }) => {
  await meeting(page);
  await under(page, barA2({}));
  await shot(page, "a2-1-korrigiert");
  const one = D.fixes[1] ?? D.fixes[0];
  await meeting(page);
  await under(page, barA2({ [one.name]: "hover" }));
  await shot(page, "a2-2-zeigen");
  await meeting(page, summaryWith([one.name]));
  await under(page, barA2({ [one.name]: "undone" }));
  await shot(page, "a2-3-zurueck");
  await vocab(page, "a");
  await shot(page, "a2-4-woerterbuch");
});

// ── A3 · Robin 18.12.: "lantern bleibt · Doch Lanternly" was unclear.
// Each chip says what happened and how to take it back, in plain words.
const chipA3 = (f: Fix, undone: boolean) => {
  const pair = `${esc(f.heard)} <span style="color:${V}ink-3)">→</span> ${esc(f.name)}`;
  const link = (t: string) =>
    `<button style="all:unset;cursor:pointer;margin-left:8px;color:${V}logo-primary)">${t}</button>`;
  return undone
    ? `<span style="display:inline-flex;align-items:center;height:24px;padding:0 9px;border-radius:12px;border:1px dashed ${V}line-strong);font-size:12px;color:${V}ink-3)"><span style="text-decoration:line-through">${pair}</span>${link("Wiederherstellen")}</span>`
    : `<span style="display:inline-flex;align-items:center;height:24px;padding:0 9px;border-radius:12px;border:1px solid ${V}line);font-size:12px;color:${V}ink-2)">${pair}${link("Rückgängig")}</span>`;
};
const barA3 = (undone: string[]) => {
  const left = D.fixes.filter((f) => !undone.includes(f.name)).length;
  return `<div style="margin-top:16px;display:flex;flex-direction:column;gap:7px" data-name-check>
  <div style="display:flex;align-items:center;gap:7px;font-size:12px;color:${V}ink-3)">${globe}<span>${left} ${left === 1 ? "Name" : "Namen"} automatisch korrigiert, auch im Transkript</span>${left > 1 ? `<button style="all:unset;cursor:pointer;margin-left:auto">Alle rückgängig</button>` : ""}</div>
  <div style="display:flex;flex-wrap:wrap;gap:5px">${D.fixes.map((f) => chipA3(f, undone.includes(f.name))).join("")}</div>
</div>`;
};

test("A3 · jeder Chip sagt, was passiert ist, und Rückgängig", async ({ page }) => {
  await meeting(page);
  await under(page, barA3([]));
  await shot(page, "a3-1-korrigiert");
  const one = D.fixes[1] ?? D.fixes[0];
  await meeting(page, summaryWith([one.name]));
  await under(page, barA3([one.name]));
  await shot(page, "a3-2-rueckgaengig");
  await vocab(page, "a");
  await shot(page, "a3-3-woerterbuch");
});

test("B · im Text markiert, ein Klick nimmt es zurück", async ({ page }) => {
  await meeting(page);
  const mark = `border-bottom:1.5px dotted color-mix(in srgb, ${V}logo-primary) 75%, transparent);padding-bottom:1px`;
  await markInSummary(page, D.fixes.map((f) => f.name), mark);
  await under(
    page,
    `<div style="margin-top:18px;display:flex;align-items:center;gap:8px;font-size:12.5px;color:${V}ink-3)">${globe}<span><span style="border-bottom:1.5px dotted ${V}logo-primary)">${D.fixes.length} Namen</span> ${searchedNote} und korrigiert. Zeig auf einen Namen, um das Original zu sehen.</span><button style="all:unset;cursor:pointer;margin-left:auto">Alle rückgängig</button></div>`,
  );
  await shot(page, "b-1-markiert");
  // Hover over the first corrected name: a small card with the original.
  const f = D.fixes[0];
  await page.evaluate(
    ({ f, card }) => {
      const span = Array.from(
        document.querySelectorAll<HTMLElement>("[data-fix-part=summary] span"),
      ).find((s) => s.textContent === f.name && s.style.borderBottom)!;
      span.style.background = "color-mix(in srgb, var(--color-logo-primary) 18%, transparent)";
      span.style.borderRadius = "3px";
      const r = span.getBoundingClientRect();
      const c = document.createElement("div");
      c.innerHTML = card;
      Object.assign(c.style, {
        position: "fixed",
        left: `${r.left}px`,
        top: `${r.bottom + 6}px`,
        zIndex: "50",
      });
      document.body.append(c);
    },
    {
      f,
      card: `<div style="width:300px;padding:12px 14px;border-radius:10px;background:var(--color-surface, #232428);border:1px solid var(--color-line-strong);box-shadow:0 8px 24px rgba(0,0,0,.35);font-size:12.5px">
  <div style="color:var(--color-ink-3);margin-bottom:6px">Gehört als</div>
  <div style="font-size:14px;margin-bottom:8px">${old(f.heard)} <span style="color:var(--color-ink-3)">→</span> <b style="font-weight:500">${esc(f.name)}</b></div>
  <div style="color:var(--color-ink-3);margin-bottom:10px">${f.kind} · ${f.searched ? "per Websuche bestätigt" : "bekannter Name"} · ${total(f)}× geändert</div>
  <div style="display:flex;gap:8px"><button style="all:unset;cursor:pointer;padding:4px 10px;border-radius:7px;background:var(--color-wash);border:1px solid var(--color-line)">${undoIcon} Rückgängig</button><button style="all:unset;cursor:pointer;padding:4px 10px;color:var(--color-ink-3)">Im Transkript zeigen</button></div>
</div>`,
    },
  );
  await shot(page, "b-2-hover");
  await vocab(page, "b");
  await shot(page, "b-3-woerterbuch");
});

// ── C · Karte mit Liste, Merken pro Name ─────────────────────────────
const toggle = (on: boolean) =>
  `<span style="display:inline-block;width:28px;height:16px;border-radius:8px;background:${on ? `${V}logo-primary)` : `${V}line-strong)`};position:relative;vertical-align:middle"><span style="position:absolute;top:2px;${on ? "right" : "left"}:2px;width:12px;height:12px;border-radius:6px;background:#fff"></span></span>`;
const cardC = (undone: string[]) => `<section class="vb-card" style="margin-top:18px;padding:14px 16px" data-name-check>
  <div style="display:flex;align-items:center;gap:8px;margin-bottom:4px"><h3 style="font-size:13px;color:${V}ink-2);font-weight:500">Korrigierte Namen</h3><span style="font-size:12px;color:${V}ink-3)">${globe} ${searchedNote}</span><button style="all:unset;cursor:pointer;margin-left:auto;font-size:12px;color:${V}ink-3)">Alle rückgängig</button></div>
  <div style="display:grid;grid-template-columns:1fr auto auto auto;column-gap:18px;align-items:center;font-size:13px">
  <div style="font-size:11px;color:${V}ink-3);padding:6px 0">Name</div><div style="font-size:11px;color:${V}ink-3)">Wo</div><div style="font-size:11px;color:${V}ink-3)">Künftig merken</div><div></div>
  ${D.fixes
    .map((f) => {
      const u = undone.includes(f.name);
      const b = `border-top:1px solid ${V}line);padding:8px 0`;
      return `<div style="${b}">${u ? `<span style="color:${V}ink-3)">${esc(f.heard)} · zurückgenommen</span>` : `${old(f.heard)} <span style="color:${V}ink-3)">→</span> ${esc(f.name)} <span style="font-size:11.5px;color:${V}ink-3);margin-left:6px">${f.kind}${f.searched ? " · Websuche" : ""}</span>`}</div>
      <div style="${b};font-size:12px;color:${V}ink-3)">${u ? "–" : `${f.summary}× Zusammenfassung, ${f.transcript}× Transkript`}</div>
      <div style="${b}">${toggle(!u)}</div>
      <div style="${b}"><button style="all:unset;cursor:pointer;font-size:12px;color:${u ? `${V}logo-primary)` : `${V}ink-3)`}">${u ? "Wiederherstellen" : "Rückgängig"}</button></div>`;
    })
    .join("")}
  </div>
</section>`;

test("C · Karte mit Liste und Merken pro Name", async ({ page }) => {
  await meeting(page);
  await under(page, cardC([]));
  await shot(page, "c-1-karte");
  const one = D.fixes[1] ?? D.fixes[0];
  await meeting(page, summaryWith([one.name]));
  await under(page, cardC([one.name]));
  await shot(page, "c-2-einer-zurueck");
  await vocab(page, "c");
  await shot(page, "c-3-woerterbuch");
});

// ── D · Eine Zeile, Vorher/Nachher-Ansicht ───────────────────────────
test("D · eine Zeile, Vorher/Nachher im Text", async ({ page }) => {
  await meeting(page);
  await under(
    page,
    `<div style="margin-top:18px;display:flex;align-items:center;gap:8px;font-size:12.5px;color:${V}ink-3)">${globe}<span>${D.fixes.length} Namen ${searchedNote} und korrigiert</span><button style="all:unset;cursor:pointer;color:${V}logo-primary)">Änderungen zeigen</button></div>`,
  );
  await shot(page, "d-1-zeile");
  await meeting(page);
  const ins = `color:${V}text);background:color-mix(in srgb, #34c759 16%, transparent);border-radius:3px;padding:0 2px`;
  await page.evaluate(
    ({ fixes, ins, oldStyle, undo }) => {
      const box = document.querySelector("[data-fix-part=summary]")!;
      const w = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
      const nodes: Text[] = [];
      while (w.nextNode()) nodes.push(w.currentNode as Text);
      for (const n of nodes) {
        let html = n.data.replace(/&/g, "&amp;").replace(/</g, "&lt;");
        let hit = false;
        for (const f of fixes) {
          if (html.includes(f.name)) {
            hit = true;
            html = html
              .split(f.name)
              .join(
                `<span style="${oldStyle}">${f.heard}</span> <span style="${ins}">${f.name}</span><button title="Rückgängig" style="all:unset;cursor:pointer;vertical-align:-1px;margin-left:3px;color:var(--color-ink-3)">${undo}</button>`,
              );
          }
        }
        if (hit) {
          const s = document.createElement("span");
          s.innerHTML = html;
          n.replaceWith(s);
        }
      }
    },
    {
      fixes: D.fixes,
      ins,
      oldStyle: `color:var(--color-ink-3);text-decoration:line-through`,
      undo: undoIcon,
    },
  );
  await under(
    page,
    `<div style="margin-top:18px;display:flex;align-items:center;gap:8px;font-size:12.5px;color:${V}ink-3)">${globe}<span>${D.fixes.length} Namen ${searchedNote} und korrigiert</span><button style="all:unset;cursor:pointer;color:${V}logo-primary)">Änderungen ausblenden</button><button style="all:unset;cursor:pointer;margin-left:auto">Alle rückgängig</button></div>`,
  );
  await shot(page, "d-2-aenderungen");
  await models(page, true);
  await shot(page, "d-3-modelle");
});

// ── Where the learned confusions show ────────────────────────────────
async function vocab(page: Page, v: "a" | "b" | "c") {
  const pairs = [
    ...D.fixes.map((f) => ({ heard: f.heard, word: f.name, meeting: D.title, days: 0 })),
    ...D.learned,
  ];
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "vocabulary",
    glossary: ["Sokki", ...D.fixes.map((f) => f.name)],
    heardAs: v === "a" || v === "c" ? pairs.map((p) => ({ heard: p.heard, word: p.word })) : [],
  });
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.getByText(/Gehört als|Abkürzungen/).first().waitFor();
  const ago = (d: number) => (d === 0 ? "heute" : `vor ${d} Tagen`);
  await page.evaluate(
    ({ v, pairs, title, card }) => {
      const heading = Array.from(document.querySelectorAll("h2")).find(
        (h) => h.textContent === "Gehört als",
      );
      if (v === "a" && heading) {
        // The chips get where each came from.
        const sec = heading.closest("section")!;
        sec.querySelectorAll("li").forEach((li, i) => {
          const p = pairs[i];
          li.querySelector("button")!.insertAdjacentHTML(
            "beforebegin",
            `<span style="font-size:11px;color:var(--color-ink-3);margin:0 4px 0 2px">· ${p.meeting === title ? "heute" : p.meeting}</span>`,
          );
        });
        sec.querySelector("p")!.textContent =
          "So schreibt die Spracherkennung diese Wörter. Sokki hat sie sich selbst vorgesprochen, beim Zusammenfassen im Web geprüft oder gesehen, wie du sie korrigiert hast. Diktate und Meetings bekommen sie genau so korrigiert.";
        sec.scrollIntoView({ block: "center" });
      }
      if ((v === "b" || v === "c") && card) {
        const first = document.querySelector<HTMLElement>(".vb-card")!;
        const el = document.createElement("section");
        el.className = "vb-card p-4 flex flex-col gap-2";
        el.innerHTML = card;
        first.after(el);
        el.scrollIntoView({ block: "center" });
      }
      if (v === "c" && heading) heading.closest("section")!.scrollIntoView({ block: "center" });
    },
    {
      v,
      pairs,
      title: D.title,
      card:
        v === "b"
          ? `<h2 class="text-[13px] text-ink-3">Aus Meetings gelernt</h2>
<p class="text-[12px] text-ink-3">Beim Zusammenfassen hat Claude diese Namen im Web geprüft. Sokki schreibt sie ab jetzt gleich richtig und achtet in neuen Meetings auf die Verwechslung.</p>
<ul style="display:flex;flex-direction:column">${pairs
              .map(
                (p) =>
                  `<li style="display:flex;align-items:center;gap:10px;padding:8px 0;border-top:1px solid var(--color-line);font-size:13px"><span style="font-family:ui-monospace,monospace;font-size:12px;color:var(--color-ink-3)">${p.heard}</span><span style="color:var(--color-ink-3)">→</span>${p.word}<span style="font-size:12px;color:var(--color-ink-3);margin-left:6px">${p.meeting} · ${ago(p.days)}</span><button style="all:unset;cursor:pointer;margin-left:auto;font-size:12px;color:var(--color-ink-3)">Vergessen</button></li>`,
              )
              .join("")}</ul>`
          : "",
    },
  );
}

/** Models › Language model with the switch (shared by every version). */
async function models(page: Page, learned = false) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "models",
    meetingSettings: { summary_enabled: true, llm_provider: "claude_cli", cli_model: "sonnet" },
    extra: {
      find_llm_clis: [{ provider: "claude_cli", path: "/x/claude", logged_in: true }],
      meeting_llm_status: { state: "ready", detail: "sonnet" },
    },
  });
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.getByRole("tab", { name: "Sprachmodell" }).click();
  await page.getByText("Bereit. Transkripte gehen an Anthropic.").waitFor();
  await page.evaluate(
    ({ html }) => {
      const ok = Array.from(document.querySelectorAll("*")).find(
        (e) => e.childElementCount <= 1 && e.textContent === "Bereit. Transkripte gehen an Anthropic.",
      ) as HTMLElement;
      const el = document.createElement("div");
      el.innerHTML = html;
      ok.closest("div")!.append(el);
    },
    {
      html: `<div style="margin-top:12px;padding-top:12px;border-top:1px solid var(--color-line);display:flex;gap:12px;align-items:flex-start">
  <div style="flex:1"><div style="font-size:13px">Namen im Web prüfen</div>
  <div style="font-size:12px;color:var(--color-ink-3);margin-top:3px;line-height:1.5">Firmen, Produkte und Orte, die die Spracherkennung falsch hört, schlägt Claude beim Zusammenfassen nach. Die Suchanfragen mit diesen Namen gehen an Anthropics Websuche. Namen von Personen aus dem Meeting sucht Sokki nie. Etwa 2–8 Sekunden länger.</div></div>
  ${toggle(true)}</div>${learned ? `<div style="margin-top:10px;font-size:12px;color:var(--color-ink-3)">Gelernte Verwechslungen: ${D.fixes.length + D.learned.length} · ${[...D.fixes.map((f) => f.heard + " → " + f.name), ...D.learned.map((l) => l.heard + " → " + l.word)].slice(0, 4).join(", ")} … <span style="color:var(--color-logo-primary)">Alle zeigen ›</span></div>` : ""}`,
    },
  );
}

test("Schalter · Modelle › Sprachmodell (für alle Versionen gleich)", async ({ page }) => {
  await models(page);
  await shot(page, "schalter");
});
