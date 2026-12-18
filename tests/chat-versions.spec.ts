import { test, type Page } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import { open } from "./fake-app";

// "Frag Sokki" instead of "Suchen" (Robin, 17 Dec 2026): a chat that uses the
// model Sokki writes summaries with, reaches the sokki CLI, and answers about
// Sokki, meetings, dictations, settings, or does a task. Design exploration,
// not a regression test: the real main window of the fake app (invented
// people and text), with the sidebar's "Suchen" renamed and its page
// replaced by each version. Every board is written twice: a PNG, and the
// window's DOM with the app's CSS as a .dc.html for the design canvas.
// Runs only with DESIGN=1: DESIGN=1 PW_PORT=1437 bunx playwright test tests/chat-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/chat-versions";
test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

const W = 1280;
const H = 800;

const CSS = `
#cz{position:absolute;inset:0;display:flex;flex-direction:column;color:var(--color-text);font-size:14px;-webkit-font-smoothing:antialiased}
#cz *{box-sizing:border-box}
#cz .col{width:720px;margin:0 auto}
#cz .head{display:flex;align-items:center;justify-content:space-between;padding:22px 0 10px}
#cz h1{font-size:26px;font-weight:700;letter-spacing:-.01em;margin:0}
#cz .ink2{color:var(--color-ink-2)}
#cz .ink3{color:var(--color-ink-3)}
#cz .small{font-size:12px;line-height:17px}
#cz .chip{display:inline-flex;align-items:center;gap:6px;height:26px;padding:0 10px;border-radius:999px;border:1px solid var(--color-line-strong);font-size:12px;color:var(--color-ink-2);white-space:nowrap}
#cz .chip b{font-weight:600;color:var(--color-text)}
#cz .dot{width:7px;height:7px;border-radius:50%;background:var(--color-moss);display:inline-block}
#cz .field{display:flex;align-items:center;gap:10px;min-height:44px;padding:0 8px 0 14px;border-radius:12px;background:rgba(128,128,128,.12);border:1px solid rgba(138,180,255,.55);font-size:15px}
#cz .field .q{flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#cz .field .ph{flex:1;color:var(--color-ink-3)}
#cz .caret{display:inline-block;width:1.5px;height:17px;background:#8ab4ff;vertical-align:-3px;margin-left:1px}
#cz .send{height:30px;padding:0 10px;border-radius:8px;background:#3567cc;color:#fff;font-size:13px;font-weight:500;display:inline-flex;align-items:center;gap:6px;white-space:nowrap}
#cz .send.off{background:rgba(128,128,128,.18);color:var(--color-ink-2)}
#cz kbd{display:inline-flex;align-items:center;justify-content:center;height:18px;min-width:18px;padding:0 4px;border-radius:4px;font-family:inherit;font-size:11px;font-weight:500;border:1px solid var(--color-line-strong);color:var(--color-ink-2)}
#cz .send kbd{border-color:rgba(255,255,255,.35);color:#fff}
#cz .lab{font-size:11px;font-weight:600;letter-spacing:.05em;text-transform:uppercase;color:var(--color-ink-3)}
#cz .ex{display:flex;align-items:flex-start;gap:10px;padding:9px 12px;border-radius:10px;font-size:14px;line-height:20px}
#cz .ex:hover{background:var(--color-wash)}
#cz .ex .i{color:var(--color-ink-3);margin-top:2px;flex-shrink:0}
#cz .card{border:1px solid var(--color-line-strong);border-radius:12px;padding:12px 14px;display:flex;flex-direction:column;gap:6px}
#cz .card .t{font-size:13px;font-weight:600}
#cz .card .d{font-size:13px;line-height:19px;color:var(--color-ink-2)}
#cz .msgs{flex:1;min-height:0;overflow:hidden;padding:8px 0 12px;display:flex;flex-direction:column;gap:18px}
#cz .me{align-self:flex-end;max-width:520px;padding:9px 13px;border-radius:14px 14px 4px 14px;background:rgba(128,128,128,.16);font-size:14px;line-height:21px}
#cz .bot{display:flex;flex-direction:column;gap:8px;font-size:15px;line-height:24px}
#cz .trace{display:flex;align-items:center;gap:6px;font-size:12px;color:var(--color-ink-3)}
#cz .cite{display:inline-flex;align-items:center;gap:4px;height:20px;padding:0 7px;margin:0 1px;border-radius:6px;background:rgba(138,180,255,.13);color:#bcd3ff;font-size:12px;font-weight:500;vertical-align:1px;white-space:nowrap}
#cz .quote{display:flex;gap:12px;padding:8px 12px;border-radius:10px;background:var(--color-wash);font-size:13px;line-height:19px}
#cz .quote .ts{width:62px;flex-shrink:0;color:var(--color-ink-3);font-variant-numeric:tabular-nums}
#cz .quote .who{font-weight:600;color:var(--color-ink-2)}
#cz .ask{border:1px solid rgba(245,177,76,.55);background:rgba(245,177,76,.06);border-radius:12px;padding:12px 14px;display:flex;flex-direction:column;gap:9px}
#cz .ask .top{display:flex;align-items:center;gap:8px;font-size:13px;font-weight:600;color:#f5b14c}
#cz .ask .row{display:grid;grid-template-columns:70px 1fr;gap:4px 10px;font-size:13px;line-height:19px}
#cz .ask .row span:nth-child(odd){color:var(--color-ink-3)}
#cz .ask .body{font-size:13px;line-height:19px;padding:8px 10px;border-radius:8px;background:var(--color-wash);color:var(--color-ink-2)}
#cz .btns{display:flex;align-items:center;gap:8px}
#cz .btn{height:28px;padding:0 12px;border-radius:7px;background:rgba(128,128,128,.18);font-size:13px;font-weight:500;display:inline-flex;align-items:center;gap:6px;white-space:nowrap;color:var(--color-text)}
#cz .btn.blue{background:#3567cc;color:#fff}
#cz .btn.ghost{background:transparent;color:var(--color-ink-2)}
#cz .btn kbd{border-color:rgba(255,255,255,.3);color:inherit}
#cz .foot{padding:10px 0 16px}
#cz .grid2{display:grid;grid-template-columns:1fr 1fr;gap:4px 16px}
#cz .grid3{display:grid;grid-template-columns:1fr 1fr 1fr;gap:10px}
#cz .tile{border:1px solid var(--color-line-strong);border-radius:12px;padding:12px;display:flex;flex-direction:column;gap:6px;min-height:104px}
#cz .tile .q{font-size:13.5px;line-height:19px}
#cz .hit{display:flex;gap:10px;padding:7px 10px;border-radius:8px;font-size:13px;line-height:18px}
#cz .hit.sel{background:var(--color-wash)}
#cz .hit .m{width:150px;flex-shrink:0;color:var(--color-ink-3);font-size:12px}
#cz mark{background:rgba(138,180,255,.22);color:var(--color-text);border-radius:3px;padding:0 2px}
#cz .pane{border-left:1px solid var(--color-line);background:var(--color-log-surface,rgba(0,0,0,.15));display:flex;flex-direction:column}
#cz .turn{display:flex;gap:12px;padding:7px 10px;border-radius:8px;font-size:14px;line-height:21px}
#cz .turn .ts{width:44px;flex-shrink:0;font-size:12px;color:var(--color-ink-3);padding-top:2px;font-variant-numeric:tabular-nums}
#cz .turn.dim{color:var(--color-ink-2)}
#cz .turn.hl{background:rgba(138,180,255,.11);box-shadow:inset 0 0 0 1px rgba(138,180,255,.35)}
#cz .cmd{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;padding:7px 10px;border-radius:8px;background:rgba(0,0,0,.28);color:var(--color-ink-2)}
#cz .sw{width:30px;height:18px;border-radius:9px;background:#3567cc;position:relative;flex-shrink:0;display:inline-block}
#cz .sw::after{content:"";position:absolute;right:2px;top:2px;width:14px;height:14px;border-radius:50%;background:#fff}
#cz .sheet{position:absolute;left:0;right:0;bottom:0;border-top:1px solid var(--color-line-strong);border-radius:16px 16px 0 0;background:var(--color-background);box-shadow:0 -16px 40px rgba(0,0,0,.45);display:flex;flex-direction:column}
#cz .bar{position:absolute;left:50%;transform:translateX(-50%);bottom:14px;width:720px}
`;

// lucide icons, as the app draws them
const ic = (d: string, s = 16) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
const I = {
  chat: '<path d="M7.9 20A9 9 0 1 0 4 16.1L2 22Z"></path>',
  search:
    '<path d="m21 21-4.34-4.34"></path><circle cx="11" cy="11" r="8"></circle>',
  info: '<circle cx="12" cy="12" r="10"></circle><path d="M12 16v-4"></path><path d="M12 8h.01"></path>',
  mic: '<path d="M12 19v3"></path><path d="M19 10v2a7 7 0 0 1-14 0v-2"></path><rect x="9" y="2" width="6" height="13" rx="3"></rect>',
  text: '<path d="M15 12h-5"></path><path d="M15 8h-5"></path><path d="M19 17V5a2 2 0 0 0-2-2H4"></path><path d="M8 21h12a2 2 0 0 0 2-2v-1a1 1 0 0 0-1-1H11a1 1 0 0 0-1 1v1a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v2a1 1 0 0 0 1 1h3"></path>',
  gear: '<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"></path><circle cx="12" cy="12" r="3"></circle>',
  zap: '<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"></path>',
  check: '<path d="M20 6 9 17l-5-5"></path>',
  hand: '<path d="M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2"></path><path d="M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2"></path><path d="M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8"></path><path d="M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15"></path>',
  play: '<polygon points="6 3 20 12 6 21 6 3"></polygon>',
  chevron: '<path d="m6 9 6 6 6-6"></path>',
  laptop:
    '<rect width="18" height="12" x="3" y="4" rx="2" ry="2"></rect><line x1="2" x2="22" y1="20" y2="20"></line>',
  up: '<path d="m5 12 7-7 7 7"></path><path d="M12 19V5"></path>',
};

/** Where the answer runs, in plain words (Claude Code signed in, as on most
 * test Macs; the built-in model in board A3). */
const RUNS_CLAUDE = `<span class="chip"><span class="dot"></span><b>Claude Code</b> · dein Abo ${ic(I.chevron, 12)}</span>`;
const RUNS_GEMMA = `<span class="chip"><span class="dot"></span><b>Gemma</b> · auf diesem Mac ${ic(I.chevron, 12)}</span>`;
const WHERE_CLAUDE = `Antwortet mit Claude Code in deinem Abo: deine Frage und die gefundenen Stellen gehen an Anthropic, unter deinem Konto. Bevor Sokki etwas sendet, löscht oder ändert, fragt es dich.`;

const EXAMPLES: [string, string, string][] = [
  [I.info, "Sokki", "Was kann Sokki alles, und was verlässt meinen Mac?"],
  [I.mic, "Meetings", "Was haben wir zum Export beschlossen?"],
  [I.text, "Diktate", "Mein Diktat von heute Mittag, das in Mail ging"],
  [I.gear, "Einstellung", "Behalte Bildschirmvideos nur noch 30 Tage"],
  [
    I.zap,
    "Erledigen",
    "Schick Jonas die offenen Aufgaben aus der Wochenplanung",
  ],
  [
    I.zap,
    "Erledigen",
    "Leg die Notizen dieser Woche als eine Datei auf den Schreibtisch",
  ],
];

const cite = (label: string) =>
  `<span class="cite">${ic(I.play, 9)}${label}</span>`;

const ANSWER = `
<div class="trace">${ic(I.search, 12)} Gesucht: „Export“ in Meetings · 5 Stellen · 0,04 s</div>
<div>Der Export kommt erst mit Version 1.5: Jonas hat es vorgeschlagen, du hast zugestimmt ${cite("Wochenplanung Produkt · 00:06")} ${cite("00:12")}. Bis dahin baut Jonas eine Vorschau, bis Freitag ${cite("Kundengespräch Lieferzeiten · 10:18")}.</div>
<div class="quote"><span class="ts">00:06</span><span><span class="who">Jonas Weber</span> · Ich würde den Export lieber auf 1.5 schieben.</span></div>
<div class="quote"><span class="ts">00:12</span><span><span class="who">Du</span> · Einverstanden. Dann geht 1.4 am Donnerstag raus.</span></div>
<div class="quote"><span class="ts">10:18</span><span><span class="who">Jonas Weber</span> · Ich kann den Export bis Freitag als Vorschau bauen.</span></div>`;

const Q1 = "Was haben wir zum Export beschlossen, und wer baut die Vorschau?";
const Q2 = "Schick Jonas kurz, dass die Vorschau bis Freitag reicht.";

const MAIL_ASK = (
  extra = "",
) => `<div class="ask"><div class="top">${ic(I.hand, 14)} Sokki möchte eine Mail senden. Senden?</div>
<div class="row"><span>An</span><span>Jonas Weber &lt;jonas@example.org&gt;</span><span>Betreff</span><span>Vorschau Export</span></div>
<div class="body">Hallo Jonas, die Vorschau bis Freitag reicht uns, der Export selbst kommt dann mit 1.5. Danke dir!</div>
${extra}<div class="btns"><span class="btn blue">Senden <kbd>↩</kbd></span><span class="btn">Ändern</span><span class="btn ghost">Nicht senden <kbd>esc</kbd></span><span class="small ink3" style="margin-left:auto">Über Mail, von deinem Konto · lässt sich nicht zurückholen</span></div></div>`;

const field = (q: string, extra = "") =>
  `<div class="field">${ic(I.chat, 16)}${q ? `<span class="q">${q}<span class="caret"></span></span>` : `<span class="ph">Frag Sokki, oder tippe ein Wort zum Suchen</span>`}${extra}<span class="send${q ? "" : " off"}">Fragen <kbd>↩</kbd></span></div>`;

// ---- the real window, then the version ----------------------------------

async function base(page: Page, section = "search") {
  await open(page, { lang: "de", theme: "dark", section });
  await page.setViewportSize({ width: W, height: H });
  await page.waitForTimeout(700);
  await page.addStyleTag({ content: CSS });
  // The sidebar's first row: "Suchen" becomes "Frag Sokki" (⌘K stays).
  await page.evaluate(
    ([chat]) => {
      const nav = document.querySelector("nav[aria-label=Sections]")!;
      const b = nav.querySelector("button") as HTMLElement;
      b.querySelector("svg")!.outerHTML = chat;
      b.querySelector(".truncate")!.textContent = "Frag Sokki";
    },
    [ic(I.chat).replace("<svg ", '<svg class="shrink-0" ')],
  );
}

/** Replace the page (the scroll area right of the sidebar) with `html`. */
async function page_(page: Page, html: string) {
  await page.evaluate((h) => {
    const p = document.querySelector("[data-search-page]") as HTMLElement;
    const scroller = p.closest(".overflow-y-auto") as HTMLElement;
    scroller.style.position = "relative";
    scroller.innerHTML = `<div id="cz">${h}</div>`;
  }, html);
  await page.waitForTimeout(200);
}

/** Make the sidebar row look selected or not (D draws on Meetings). */
async function selectRow(page: Page, index: number) {
  await page.evaluate((i) => {
    const rows = [
      ...document.querySelectorAll("nav[aria-label=Sections] button"),
    ] as HTMLElement[];
    const on = rows.find((r) => r.getAttribute("aria-current") === "page")!;
    const off = rows[i];
    const a = on.className;
    on.className = off.className;
    off.className = a;
    on.removeAttribute("aria-current");
    off.setAttribute("aria-current", "page");
  }, index);
}

/** PNG plus a self-contained .dc.html: the window's DOM and every CSS rule
 * the page has, with the theme's variables resolved (no vh, fixed size). */
async function shot(page: Page, name: string, title: string) {
  mkdirSync(`${OUT}/dc`, { recursive: true });
  await page.screenshot({ path: `${OUT}/${name}.png` });
  const { css, html } = await page.evaluate(() => {
    const rules: string[] = [];
    for (const sh of [...document.styleSheets]) {
      try {
        for (const r of [...sh.cssRules]) {
          const t = r.cssText;
          if (t.startsWith("@font-face") || t.startsWith("@import")) continue;
          rules.push(t.replace(/url\([^)]*\)/g, "none"));
        }
      } catch {
        /* cross-origin sheet */
      }
    }
    const cs = getComputedStyle(document.documentElement);
    const vars: string[] = [];
    for (let i = 0; i < cs.length; i++) {
      const k = cs[i];
      if (k.startsWith("--")) vars.push(`${k}:${cs.getPropertyValue(k)}`);
    }
    const bodyCs = getComputedStyle(document.body);
    const root = document
      .getElementById("root")!
      .cloneNode(true) as HTMLElement;
    root.querySelectorAll("script,iframe").forEach((n) => n.remove());
    root.querySelectorAll(".h-screen").forEach((n) => {
      (n as HTMLElement).classList.remove("h-screen");
      (n as HTMLElement).style.height = "800px";
    });
    return {
      css:
        rules.join("\n") +
        `\n.dc-root{${vars.join(";")};width:1280px;height:800px;overflow:hidden;position:relative;font-family:${bodyCs.fontFamily};color:${bodyCs.color};background:${bodyCs.backgroundColor};font-size:${bodyCs.fontSize};line-height:${bodyCs.lineHeight}}`,
      html: root.innerHTML,
    };
  });
  const doc = `<!doctype html>
<html lang="de">
<head>
<meta charset="utf-8">
<title>${title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<style>
body{margin:0}
${css}
</style>
</helmet>
<div class="dc-root dark">${html}</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"$preview":{"width":${W},"height":${H}}}'>
class Component extends DCLogic {
  renderVals() { return {}; }
}
</script>
</body>
</html>
`;
  writeFileSync(`${OUT}/dc/${name}.dc.html`, doc);
}

const examplesList = () =>
  EXAMPLES.map(
    ([icon, lab, q]) =>
      `<div class="ex"><span class="i">${ic(icon, 15)}</span><span><span class="lab">${lab}</span><br>${q}</span></div>`,
  ).join("");

// ---- A · one field: typing searches at once, ↩ asks (Empfehlung) --------

test("A1 leer", async ({ page }) => {
  await base(page);
  await page_(
    page,
    `<div class="col" style="flex:1;display:flex;flex-direction:column">
<div class="head"><h1>Frag Sokki</h1>${RUNS_CLAUDE}</div>
<p class="ink2" style="margin:2px 0 18px;font-size:14px;line-height:21px">Frag nach Meetings und Diktaten, nach Sokki selbst, oder lass Sokki etwas erledigen. Jede Antwort zeigt die Stellen, an denen es gesagt wurde.</p>
<div class="lab" style="padding:0 12px 6px">Zum Beispiel</div>
<div class="grid2">${examplesList()}</div>
<div style="flex:1"></div>
<div class="foot">${field("")}<p class="small ink3" style="margin:8px 2px 0">Beim Tippen erscheinen sofort die passenden Stellen, ohne Modell. ↩ fragt Sokki. ${WHERE_CLAUDE}</p></div>
</div>`,
  );
  await shot(
    page,
    "A1-leer",
    "A · Ein Feld: leer, mit Beispielen · Empfehlung",
  );
});

test("A2 tippen sucht sofort", async ({ page }) => {
  await base(page);
  const hits = [
    [
      "Wochenplanung Produkt · 00:06",
      "Jonas: Ich würde den <mark>Export</mark> lieber auf 1.5 schieben.",
    ],
    [
      "Wochenplanung Produkt · Notiz",
      "<mark>Export</mark>: erst nach 1.5, Vorschau für zwei Kunden",
    ],
    [
      "Kundengespräch Lieferzeiten · 10:18",
      "Jonas: Ich kann den <mark>Export</mark> bis Freitag als Vorschau bauen.",
    ],
  ];
  await page_(
    page,
    `<div class="col" style="flex:1;display:flex;flex-direction:column">
<div class="head"><h1>Frag Sokki</h1>${RUNS_CLAUDE}</div>
<div style="flex:1"></div>
<div class="card" style="padding:8px;gap:2px;margin-bottom:8px;background:var(--color-background)">
<div class="trace" style="padding:4px 10px">${ic(I.search, 12)} 5 Stellen, sofort, ohne Modell · ↑↓ wählen, Klick öffnet das Transkript</div>
${hits.map(([m, q], i) => `<div class="hit${i === 0 ? " sel" : ""}"><span class="m">${m}</span><span>${q}</span></div>`).join("")}
<div class="hit" style="color:#bcd3ff">${ic(I.chat, 14)}<span>↩ Sokki fragen: „Export“ · antwortet mit den Stellen</span></div>
</div>
<div class="foot" style="padding-top:0">${field("Export")}<p class="small ink3" style="margin:8px 2px 0"><kbd>⌘K</kbd> springt von überall in dieses Feld, wie bisher die Suche.</p></div>
</div>`,
  );
  await shot(page, "A2-tippen", "A · Tippen zeigt sofort Stellen, ↩ fragt");
});

test("A3 antwort und OK", async ({ page }) => {
  await base(page);
  await page_(
    page,
    `<div class="col" style="flex:1;display:flex;flex-direction:column;min-height:0">
<div class="head"><h1 style="font-size:20px">Frag Sokki</h1>${RUNS_CLAUDE}</div>
<div class="msgs">
<div class="me">${Q1}</div>
<div class="bot">${ANSWER}</div>
<div class="me">${Q2}</div>
<div class="bot">${MAIL_ASK()}</div>
</div>
<div class="foot">${field("")}</div>
</div>`,
  );
  await shot(
    page,
    "A3-antwort",
    "A · Antwort mit Stellen, Mail wartet aufs OK",
  );
});

test("A4 einstellung mit Gemma", async ({ page }) => {
  await base(page);
  await page_(
    page,
    `<div class="col" style="flex:1;display:flex;flex-direction:column;min-height:0">
<div class="head"><h1 style="font-size:20px">Frag Sokki</h1>${RUNS_GEMMA}</div>
<div class="msgs">
<div class="me">Behalte Bildschirmvideos nur noch 30 Tage</div>
<div class="bot">
<div class="trace">${ic(I.gear, 12)} Gelesen: Bildschirmvideos behalten = 90 Tage</div>
<div class="ask"><div class="top">${ic(I.hand, 14)} Einstellung ändern? Das löscht ältere Videos.</div>
<div class="row"><span>Was</span><span>Bildschirmvideos 30 statt 90 Tage behalten</span><span>Folge</span><span>12 Videos älter als 30 Tage werden gelöscht (3,1 GB)</span></div>
<div class="cmd">sokki config meetings.keep_video_days 30</div>
<div class="btns"><span class="btn blue">Ändern <kbd>↩</kbd></span><span class="btn ghost">Nicht ändern <kbd>esc</kbd></span><span class="small ink3" style="margin-left:auto">Die Videos lassen sich danach nicht zurückholen</span></div></div>
</div>
<div class="me">Und zieh mir die Notizen dieser Woche als eine Datei auf den Schreibtisch</div>
<div class="bot"><div class="card" style="border-color:var(--color-line-strong)"><div class="t">Das schafft Gemma auf diesem Mac nicht zuverlässig.</div><div class="d">Gemma auf diesem Mac sucht und antwortet mit Stellen. Aufgaben mit mehreren Schritten auf dem Mac erledigt Sokki mit Claude Code, Codex oder Copilot in deinem Abo.</div><div class="btns"><span class="btn">Mit Claude Code erledigen</span><span class="btn ghost">Modelle ansehen</span></div></div></div>
</div>
<div class="foot">${field("")}<p class="small ink3" style="margin:8px 2px 0">Antwortet mit Gemma auf diesem Mac: nichts verlässt den Mac.</p></div>
</div>`,
  );
  await shot(
    page,
    "A4-einstellung-gemma",
    "A · Einstellung mit OK, und was Gemma nicht kann",
  );
});

// ---- B · chat page with cards, ⌘K stays a quick palette -----------------

test("B1 leer", async ({ page }) => {
  await base(page);
  await page.evaluate(() => {
    const k = document.querySelector(
      "nav[aria-label=Sections] button kbd",
    ) as HTMLElement;
    k.textContent = "⌘J";
  });
  const tiles = EXAMPLES.map(
    ([icon, lab, q]) =>
      `<div class="tile"><span class="ink3" style="display:flex;align-items:center;gap:6px">${ic(icon, 14)}<span class="lab">${lab}</span></span><span class="q">${q}</span></div>`,
  ).join("");
  await page_(
    page,
    `<div class="col" style="flex:1;display:flex;flex-direction:column">
<div style="flex:1"></div>
<div style="text-align:center;margin-bottom:22px"><h1>Was soll Sokki tun?</h1><p class="ink2" style="margin:8px 0 0">Fragen, suchen, einstellen, erledigen.</p></div>
<div class="grid3">${tiles}</div>
<div style="flex:1"></div>
<div class="foot">${field("")}<div style="display:flex;justify-content:space-between;align-items:center;margin-top:8px">${RUNS_CLAUDE}<span class="small ink3"><kbd>⌘K</kbd> schnell suchen, auf jeder Seite</span></div></div>
</div>`,
  );
  await shot(page, "B1-leer", "B · Chat-Seite mit Beispielkarten");
});

test("B2 antwort und palette", async ({ page }) => {
  await base(page);
  await page.evaluate(() => {
    const k = document.querySelector(
      "nav[aria-label=Sections] button kbd",
    ) as HTMLElement;
    k.textContent = "⌘J";
  });
  await page_(
    page,
    `<div class="col" style="flex:1;display:flex;flex-direction:column;min-height:0">
<div class="msgs" style="padding-top:22px">
<div class="me">${Q1}</div>
<div class="bot">${ANSWER}</div>
<div class="me">${Q2}</div>
<div class="bot">${MAIL_ASK()}</div>
</div>
<div class="foot">${field("")}<div style="display:flex;justify-content:space-between;align-items:center;margin-top:8px">${RUNS_CLAUDE}<span class="small ink3"><kbd>⌘K</kbd> schnell suchen, auf jeder Seite</span></div></div>
</div>
<div style="position:absolute;inset:0;background:rgba(0,0,0,.45)"></div>
<div class="card" style="position:absolute;left:50%;top:70px;transform:translateX(-50%);width:600px;padding:8px;gap:2px;background:var(--color-background);box-shadow:0 20px 60px rgba(0,0,0,.5)">
<div class="field" style="border:none;background:transparent">${ic(I.search, 16)}<span class="q">Druckerei<span class="caret"></span></span><kbd>esc</kbd></div>
<div class="hit sel"><span class="m">Diktat · heute 12:04 · Mail</span><span>Die <mark>Druckerei</mark> soll das Angebot bis Montag schicken.</span></div>
<div class="hit"><span class="m">Herbstaktion planen · 14:31</span><span>Lea: Bei der <mark>Druckerei</mark> Kranich frage ich nach.</span></div>
<div class="hit" style="color:#bcd3ff">${ic(I.chat, 14)}<span>Sokki fragen: „Druckerei“ <kbd>⌘↩</kbd></span></div>
</div>`,
  );
  await shot(
    page,
    "B2-antwort-palette",
    "B · Antwort, Mail wartet; ⌘K-Palette darüber",
  );
});

// ---- C · answer left, the cited transcript right ------------------------

test("C1 leer", async ({ page }) => {
  await base(page);
  const can = [
    [
      I.mic,
      "Meetings",
      "4 Meetings, 145 Minuten · liest Transkripte, Notizen, Aufgaben",
    ],
    [I.text, "Diktate", "3 Diktate · liest Text und App"],
    [I.info, "Sokki", "Doku, Datenschutz, Quellcode dieser Version"],
    [I.gear, "Einstellungen", "liest alle; ändert nach deinem OK"],
    [
      I.laptop,
      "Dieser Mac",
      "Befehle nur nach deinem OK; Senden, Löschen, Bezahlen fragt jedes Mal",
    ],
  ];
  await page_(
    page,
    `<div style="flex:1;display:flex;min-height:0">
<div style="width:560px;display:flex;flex-direction:column;padding:0 28px">
<div class="head"><h1>Frag Sokki</h1></div>
<div class="lab" style="padding:6px 12px">Zum Beispiel</div>
${examplesList()}
<div style="flex:1"></div>
<div class="foot">${field("")}</div>
</div>
<div class="pane" style="flex:1;padding:22px 24px;gap:12px">
<div style="display:flex;justify-content:space-between;align-items:center"><span class="lab">Worauf Sokki zugreift</span>${RUNS_CLAUDE}</div>
${can.map(([icon, t, d]) => `<div class="card"><span class="t" style="display:flex;gap:8px;align-items:center">${ic(icon, 14)}${t}</span><span class="d">${d}</span></div>`).join("")}
<p class="small ink3" style="margin:0">${WHERE_CLAUDE}</p>
</div></div>`,
  );
  await shot(page, "C1-leer", "C · Links fragen, rechts was Sokki erreicht");
});

test("C2 antwort und OK", async ({ page }) => {
  await base(page);
  await page_(
    page,
    `<div style="flex:1;display:flex;min-height:0">
<div style="width:560px;display:flex;flex-direction:column;padding:0 28px;min-height:0">
<div class="msgs" style="padding-top:22px">
<div class="me">${Q1}</div>
<div class="bot" style="font-size:14px;line-height:22px">${ANSWER.split('<div class="quote">')[0]}</div>
<div class="me">${Q2}</div>
<div class="bot"><div class="ask"><div class="top">${ic(I.hand, 14)} Sokki möchte das ausführen:</div>
<div class="cmd">osascript mail-senden.scpt "jonas@example.org" "Vorschau Export"</div>
<div class="small ink2">Sendet eine Mail an Jonas Weber über Mail, von deinem Konto. Lässt sich nicht zurückholen.</div>
<div class="btns"><span class="btn blue">Einmal erlauben <kbd>↩</kbd></span><span class="btn">Immer für Mails an Jonas</span><span class="btn ghost">Nein <kbd>esc</kbd></span></div></div></div>
</div>
<div class="foot">${field("")}</div>
</div>
<div class="pane" style="flex:1;padding:22px 20px;gap:4px">
<div style="display:flex;justify-content:space-between;align-items:center;padding:0 10px 8px"><span class="t" style="font-weight:600">Wochenplanung Produkt · heute 10:00</span><span class="btn" style="height:26px">${ic(I.play, 11)} ab 00:06</span></div>
<div class="turn dim"><span class="ts">00:00</span><span><b>Lea Brandt</b> · Gut, dann fangen wir an. Erstes Thema ist das Release.</span></div>
<div class="turn hl"><span class="ts">00:06</span><span><b>Jonas Weber</b> · Ich würde den Export lieber auf 1.5 schieben.</span></div>
<div class="turn hl"><span class="ts">00:12</span><span><b>Du</b> · Einverstanden. Dann geht 1.4 am Donnerstag raus.</span></div>
<div class="turn dim"><span class="ts">00:19</span><span><b>Lea Brandt</b> · Und die Preise kläre ich bis Mittwoch mit dem Vertrieb.</span></div>
<div class="lab" style="padding:16px 10px 6px">Auch zitiert</div>
<div class="turn"><span class="ts">10:18</span><span><b>Jonas Weber</b> · Ich kann den Export bis Freitag als Vorschau bauen.<br><span class="small ink3">Kundengespräch Lieferzeiten · gestern</span></span></div>
</div></div>`,
  );
  await shot(
    page,
    "C2-antwort",
    "C · Zitierte Stellen rechts, Befehl wartet aufs OK",
  );
});

// ---- D · an ask bar on every page, scope follows the page ---------------

test("D1 leiste auf Meetings", async ({ page }) => {
  await base(page, "meetings");
  await page.evaluate(() => {
    const nav = document.querySelector("nav[aria-label=Sections]")!;
    // base() renamed the first row; on Meetings it is not selected.
    (nav.querySelector("button kbd") as HTMLElement).textContent = "⌘K";
  });
  await page.getByText("Wochenplanung Produkt").first().click();
  await page.waitForTimeout(400);
  await page.evaluate(
    ([html]) => {
      const main = document.querySelector(
        ".flex-1.min-w-0.flex.flex-col.overflow-hidden",
      ) as HTMLElement;
      main.style.position = "relative";
      const d = document.createElement("div");
      d.id = "cz";
      d.style.pointerEvents = "none";
      d.innerHTML = html;
      main.appendChild(d);
    },
    [
      `<div class="bar" style="bottom:64px">
<div style="display:flex;gap:6px;flex-wrap:wrap;margin-bottom:8px">
${["Was hat Jonas zugesagt?", "Schreib Lea die Aufgaben", "Was war beim letzten Mal offen?"].map((q) => `<span class="chip" style="background:var(--color-background)">${q}</span>`).join("")}
</div>
<div class="field" style="background:var(--color-background);box-shadow:0 10px 30px rgba(0,0,0,.45)">${ic(I.chat, 16)}<span class="ph">Frag zu diesem Meeting …</span><span class="chip" style="height:22px">Dieses Meeting ${ic(I.chevron, 11)}</span><kbd>⌘K</kbd></div>
</div>`,
    ],
  );
  await shot(
    page,
    "D1-leiste",
    "D · Frag-Leiste auf jeder Seite, hier im Meeting",
  );
});

test("D2 antwort als blatt", async ({ page }) => {
  await base(page, "meetings");
  await page.getByText("Wochenplanung Produkt").first().click();
  await page.waitForTimeout(400);
  await page.evaluate(
    ([html]) => {
      const main = document.querySelector(
        ".flex-1.min-w-0.flex.flex-col.overflow-hidden",
      ) as HTMLElement;
      main.style.position = "relative";
      const d = document.createElement("div");
      d.id = "cz";
      d.innerHTML = html;
      main.appendChild(d);
    },
    [
      `<div style="position:absolute;inset:0;background:rgba(0,0,0,.35)"></div>
<div class="sheet" style="top:120px">
<div style="display:flex;justify-content:space-between;align-items:center;padding:12px 24px 0"><span class="small ink2">Fragt: <b style="color:var(--color-text)">Dieses Meeting</b> · Verlauf in Frag Sokki</span>${RUNS_CLAUDE}</div>
<div class="col msgs" style="padding:12px 0">
<div class="me">${Q1}</div>
<div class="bot">${ANSWER.split('<div class="quote">')[0]}</div>
<div class="me">${Q2}</div>
<div class="bot">${MAIL_ASK()}</div>
</div>
<div class="col foot">${field("")}</div>
</div>`,
    ],
  );
  await shot(
    page,
    "D2-blatt",
    "D · Antwort als Blatt über dem Meeting, Mail wartet",
  );
});
