import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Four places to search meetings, own notes and dictations (card
// ask-meetings, design exploration, not a regression test). Each shot is the
// real main window (fake app, invented people and text); only the part the
// version is about is drawn on top.
// Runs only with DESIGN=1: DESIGN=1 SHOT_DIR=… bunx playwright test tests/ask-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/ask-versions";
test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

const CSS = `
#dz{position:fixed;inset:0;pointer-events:none;z-index:9999;font-family:ui-sans-serif,system-ui,sans-serif;color:#ecedef;-webkit-font-smoothing:antialiased}
#dz *{box-sizing:border-box}
#dz .col{position:absolute;left:180px;top:0;width:269px;height:748px;background:rgb(27,28,31);display:flex;flex-direction:column}
#dz .rd{position:absolute;left:450px;top:0;right:0;height:748px;background:#17181b;display:flex;flex-direction:column}
#dz .rdin{flex:1;min-height:0;overflow:hidden;padding:4px 48px 20px;display:flex;flex-direction:column;gap:12px}
#dz .tb{height:52px;flex-shrink:0;display:flex;align-items:center;justify-content:flex-end;gap:8px;padding:0 16px}
#dz .btn{height:28px;padding:0 12px;border-radius:7px;background:rgb(57,58,61);font-size:13px;font-weight:500;display:inline-flex;align-items:center;gap:6px;color:#ecedef;white-space:nowrap}
#dz .btn.ghost{background:rgba(128,128,128,.1);color:rgba(236,237,239,.75)}
#dz .btn.blue{background:#3567cc}
#dz .kbd{display:inline-flex;align-items:center;height:18px;padding:0 5px;border-radius:4px;background:rgba(255,255,255,.12);font-size:11px;font-weight:500;color:rgba(236,237,239,.75);letter-spacing:.02em}
#dz .h1{font-size:26px;font-weight:700;letter-spacing:-.01em;margin:0}
#dz .meta{font-size:13px;color:rgba(236,237,239,.55)}
#dz .ink2{color:rgba(236,237,239,.62)}
#dz .ink3{color:rgba(236,237,239,.45)}
#dz mark{background:rgba(138,180,255,.22);color:#ecedef;border-radius:3px;padding:0 2px}
#dz .field{display:flex;align-items:center;gap:8px;height:32px;padding:0 10px;border-radius:8px;background:rgba(128,128,128,.14);border:1px solid rgba(138,180,255,.55);font-size:13px}
#dz .field .q{flex:1;white-space:nowrap;overflow:hidden}
#dz .caret{display:inline-block;width:1.5px;height:15px;background:#8ab4ff;vertical-align:-3px;margin-left:1px}
#dz .chip{display:inline-flex;align-items:center;gap:5px;height:24px;padding:0 9px;border-radius:999px;background:rgba(128,128,128,.12);font-size:12px;color:rgba(236,237,239,.75);white-space:nowrap}
#dz .chip.on{background:rgba(138,180,255,.16);color:#bcd3ff}
#dz .hit{padding:9px 10px;border-radius:8px;display:flex;flex-direction:column;gap:3px}
#dz .hit.sel{background:rgba(128,128,128,.2)}
#dz .hit .t{font-size:13px;font-weight:600}
#dz .hit .m{font-size:12px;color:rgba(236,237,239,.5)}
#dz .hit .q{font-size:13px;line-height:18px;color:rgba(236,237,239,.85)}
#dz .grp{font-size:12px;color:rgba(236,237,239,.45);padding:10px 10px 2px}
#dz .tabs{display:inline-flex;gap:2px;padding:3px;border-radius:9px;border:1px solid rgba(128,128,128,.25);background:rgba(128,128,128,.08);align-self:flex-start}
#dz .tabs span{padding:4px 11px;border-radius:6px;font-size:13px;font-weight:500;color:rgba(236,237,239,.7)}
#dz .tabs span.on{background:rgb(57,58,61);color:#ecedef}
#dz .turn{display:flex;gap:12px;padding:7px 10px;border-radius:8px}
#dz .turn .ts{width:44px;flex-shrink:0;font-size:12px;color:rgba(236,237,239,.45);font-variant-numeric:tabular-nums;padding-top:2px}
#dz .turn .who{font-size:12px;font-weight:600;color:rgba(236,237,239,.62)}
#dz .turn .tx{font-size:15px;line-height:23px}
#dz .turn.dim .tx{color:rgba(236,237,239,.6)}
#dz .turn.hl{background:rgba(138,180,255,.11);box-shadow:inset 0 0 0 1px rgba(138,180,255,.35)}
#dz .player{display:flex;align-items:center;gap:12px;padding:10px 14px;border-radius:10px;background:rgba(128,128,128,.12)}
#dz .play{width:28px;height:28px;border-radius:50%;background:#ecedef;display:grid;place-items:center}
#dz .bar{flex:1;height:4px;border-radius:2px;background:rgba(128,128,128,.35);position:relative}
#dz .bar i{position:absolute;left:0;top:0;bottom:0;border-radius:2px;background:#8ab4ff}
#dz .bar b{position:absolute;top:-4px;width:12px;height:12px;border-radius:50%;background:#8ab4ff}
#dz .note{font-size:12px;color:rgba(236,237,239,.5);line-height:17px}
#dz .step{display:grid;grid-template-columns:18px 1fr;gap:12px}
#dz .step .rail{display:flex;flex-direction:column;align-items:center}
#dz .step .dot{width:10px;height:10px;border-radius:50%;margin-top:5px;background:rgba(236,237,239,.4)}
#dz .step .ln{flex:1;width:2px;background:rgba(128,128,128,.3);margin-top:4px}
#dz .step .lab{font-size:11px;font-weight:600;letter-spacing:.04em;text-transform:uppercase;color:rgba(236,237,239,.5)}
#dz .step .card{display:flex;flex-direction:column;gap:3px;padding:2px 0 14px}
#dz .step .tx{font-size:15px;line-height:22px}
#dz .step .m{font-size:12px;color:rgba(236,237,239,.5)}
#dz .tag{display:inline-flex;align-items:center;height:18px;padding:0 6px;border-radius:5px;font-size:11px;background:rgba(128,128,128,.16);color:rgba(236,237,239,.6)}
#dz .sw{width:30px;height:18px;border-radius:9px;background:#3567cc;position:relative;flex-shrink:0}
#dz .sw::after{content:"";position:absolute;right:2px;top:2px;width:14px;height:14px;border-radius:50%;background:#fff}
#dz .sw.off{background:rgba(128,128,128,.4)}
#dz .sw.off::after{right:auto;left:2px}
`;

const ICON_SEARCH = `<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><circle cx="7" cy="7" r="4.6"/><path d="M10.5 10.5 14 14"/></svg>`;
const PLAY = `<svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M3 1.5v9l7.5-4.5z" fill="#17181b"/></svg>`;
const MARK = (s = 22) =>
  `<svg width="${s}" height="${s}" viewBox="0 0 64 64" aria-hidden="true">${[
    [5, 10, 22],
    [13, 16, 22],
    [21, 22, 22],
    [29.5, 28, 26],
    [38, 22, 22],
    [46, 16, 22],
    [54, 10, 22],
  ]
    .map(
      ([x, y, h], i) =>
        `<rect x="${x}" y="${y}" width="5" height="${h}" rx="2.5" fill="${i === 3 ? "#8ab4ff" : "currentColor"}"/>`,
    )
    .join("")}</svg>`;

// ---- invented content -------------------------------------------------
const Q = "Fotos Agentur";
const HITS = [
  {
    t: "Herbstaktion planen",
    m: "19. Nov · 19:05 · Jonas",
    q: "Ich hole ein Angebot von der <mark>Agentur</mark> für die <mark>Fotos</mark>, bis Mittwoch.",
  },
  {
    t: "Abstimmung Druckerei",
    m: "21. Nov · 11:40 · Lena",
    q: "Die <mark>Fotos</mark> zahlen wir nicht aus dem Anzeigenbudget, das ist extra.",
  },
  {
    t: "Eigene Notiz · Herbstaktion",
    m: "19. Nov · 21:12 · du",
    q: "<mark>Fotos</mark>: aus Budget oder extra? <mark>Agentur</mark>angebot abwarten",
  },
  {
    t: "Diktat in Mail",
    m: "22. Nov · 08:31",
    q: "Hallo Jonas, kam schon das Angebot der <mark>Agentur</mark> für die <mark>Fotos</mark>?",
  },
  {
    t: "Kundengespräch Lieferzeiten",
    m: "12. Nov · 27:50 · Mara",
    q: "Die <mark>Agentur</mark> hat letztes Mal drei Wochen gebraucht.",
  },
];

const TRANSCRIPT = `
<div class="turn dim"><span class="ts">18:31</span><div><div class="who">Mara</div><div class="tx">Und wer kümmert sich um die Bilder für die Plakate?</div></div></div>
<div class="turn dim"><span class="ts">18:44</span><div><div class="who">Lena</div><div class="tx">Wir haben keine eigenen, die alten passen nicht mehr zur Aktion.</div></div></div>
<div class="turn hl"><span class="ts">19:05</span><div><div class="who">Jonas</div><div class="tx">Ich hole ein Angebot von der <mark>Agentur</mark> für die <mark>Fotos</mark>, bis Mittwoch.</div></div></div>
<div class="turn dim"><span class="ts">19:18</span><div><div class="who">Du</div><div class="tx">Gut. Dann entscheiden wir Freitag, ob das ins Budget passt.</div></div></div>
<div class="turn dim"><span class="ts">19:30</span><div><div class="who">Lena</div><div class="tx">Ich schreibe es mir auf.</div></div></div>`;

function player(keep: "kept" | "will-delete" | "deleted") {
  if (keep === "deleted")
    return `<div class="player"><span class="note">Die Aufnahme wurde nach dem Verarbeiten gelöscht. Das Transkript bleibt.</span></div>`;
  return `<div class="player"><span class="play">${PLAY}</span><span style="font-size:12px;font-variant-numeric:tabular-nums" class="ink2">19:05</span><span class="bar"><i style="width:61%"></i><b style="left:61%"></b></span><span style="font-size:12px" class="ink3">31:12</span></div>
<div style="display:flex;align-items:center;gap:10px"><span class="sw${keep === "kept" ? "" : " off"}"></span><span style="font-size:13px">Aufnahme dieses Meetings behalten</span><span class="note">${keep === "kept" ? "Bleibt, bis du sie löschst." : "Sonst gelöscht in 2 Tagen (Einstellung: Aufnahmen 3 Tage)."}</span></div>`;
}

function readerTranscript(keep: "kept" | "will-delete" | "deleted" = "kept") {
  return `<div class="rd"><div class="tb"><span class="btn ghost">Transkript kopieren</span><span class="btn ghost">Zusammenfassung kopieren</span></div>
<div class="rdin"><h1 class="h1">Herbstaktion planen</h1><div class="meta">Mi, 19. Nov., 10:00 · 31 Min. · Zoom · Mara, Lena, Jonas, du</div>
<div class="tabs" style="margin-top:6px"><span>Notizen</span><span>AI-Zusammenfassung</span><span class="on">Transkript</span></div>
${player(keep)}
<div style="display:flex;flex-direction:column;gap:2px;margin-top:4px">${TRANSCRIPT}</div></div></div>`;
}

const THREAD_STEPS = [
  {
    lab: "Erste Erwähnung",
    tx: "„Für Anzeigen sollten wir dieses Jahr mehr einplanen als letztes.“",
    m: "Kundengespräch Lieferzeiten · 12. Nov · 31:02 · Mara",
  },
  {
    lab: "Vorschlag",
    tx: "„Viertausend insgesamt, fünfzehnhundert davon für Anzeigen.“",
    m: "Herbstaktion planen · 19. Nov · 03:12 · Lena",
  },
  {
    lab: "Einwand",
    tx: "„Der Druck wird dreihundert teurer, das müssen wir irgendwo wegnehmen.“",
    m: "Abstimmung Druckerei · 21. Nov · 09:48 · Mara",
  },
  {
    lab: "Entschieden",
    tx: "„Dann gehen wir bei den Anzeigen auf zwölfhundert runter.“",
    m: "Abstimmung Druckerei · 21. Nov · 11:05 · Lena",
    dec: true,
  },
];

function thread(compact = false) {
  return THREAD_STEPS.map(
    (s, i) =>
      `<div class="step"><div class="rail"><span class="dot" style="${s.dec ? "background:#8ab4ff" : ""}"></span>${i < THREAD_STEPS.length - 1 ? '<span class="ln"></span>' : ""}</div>
<div class="card"><span class="lab" style="${s.dec ? "color:#8ab4ff" : ""}">${s.lab}</span><span class="tx" style="${compact ? "font-size:14px;line-height:20px" : ""}">${s.tx}</span><span class="m">${s.m}${s.dec ? ' · <span class="tag">aus der Liste „Entscheidungen“</span>' : ""}</span></div></div>`,
  ).join("");
}

// ---- helpers ------------------------------------------------------------
async function base(
  page: Page,
  section = "meetings",
  size = { width: 1280, height: 800 },
  recording = false,
) {
  await open(page, { lang: "de", theme: "dark", section, recording });
  await page.setViewportSize(size);
  await page.waitForTimeout(600);
  await page.addStyleTag({ content: CSS });
}

async function draw(page: Page, html: string, extraCss = "") {
  await page.evaluate(
    ([h, c]) => {
      const d = document.createElement("div");
      d.id = "dz";
      d.innerHTML = (c ? `<style>${c}</style>` : "") + h;
      document.body.appendChild(d);
    },
    [html, extraCss],
  );
  await page.waitForTimeout(150);
}

const shot = (page: Page, name: string) =>
  page.screenshot({ path: `${OUT}/${name}.png` });

function filterRow(wrap = true) {
  return `<div style="display:flex;gap:6px;${wrap ? "flex-wrap:wrap" : ""}"><span class="chip on">Alles</span><span class="chip">Meetings</span><span class="chip">Notizen</span><span class="chip">Diktate</span></div>
<div style="display:flex;gap:6px;${wrap ? "flex-wrap:wrap" : ""}"><span class="chip">Zeitraum: Nov. ▾</span><span class="chip">Person ▾</span></div>`;
}

// ---- A: field at the top of the list --------------------------------------
test("A results", async ({ page }) => {
  await base(page);
  const hits = HITS.map(
    (h, i) =>
      `<div class="hit${i === 0 ? " sel" : ""}"><span class="t">${h.t}</span><span class="m">${h.m}</span><span class="q">${h.q}</span></div>`,
  ).join("");
  await draw(
    page,
    `<div class="col"><div style="height:52px;display:flex;align-items:center;padding:0 12px 0 16px;gap:8px"><div class="field" style="flex:1">${ICON_SEARCH}<span class="q">${Q}<span class="caret"></span></span><span class="kbd">⌘F</span></div></div>
<div style="padding:0 12px 6px;display:flex;flex-direction:column;gap:6px">${filterRow()}</div>
<div style="display:flex;align-items:center;justify-content:space-between;padding:6px 18px 2px"><span class="note">12 Stellen in 5 Quellen</span><span class="tabs" style="padding:2px"><span class="on" style="padding:2px 8px;font-size:12px">Stellen</span><span style="padding:2px 8px;font-size:12px">Verlauf</span></span></div>
<div style="padding:2px 8px;display:flex;flex-direction:column;gap:2px;overflow:hidden">${hits}</div></div>
${readerTranscript("kept")}`,
  );
  await shot(page, "A-1-Stellen");
});

test("A thread", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="col"><div style="height:52px;display:flex;align-items:center;padding:0 12px 0 16px;gap:8px"><div class="field" style="flex:1">${ICON_SEARCH}<span class="q">Anzeigen Budget<span class="caret"></span></span><span class="kbd">⌘F</span></div></div>
<div style="padding:0 12px 6px;display:flex;flex-direction:column;gap:6px">${filterRow()}</div>
<div style="display:flex;align-items:center;justify-content:space-between;padding:6px 18px 2px"><span class="note">9 Stellen in 3 Meetings</span><span class="tabs" style="padding:2px"><span style="padding:2px 8px;font-size:12px">Stellen</span><span class="on" style="padding:2px 8px;font-size:12px">Verlauf</span></span></div>
<div style="padding:2px 8px;display:flex;flex-direction:column;gap:2px">
<div class="grp">Abstimmung Druckerei · 21. Nov</div><div class="hit sel"><span class="q">Entschieden: Anzeigen 1.200 €</span></div>
<div class="grp">Herbstaktion planen · 19. Nov</div><div class="hit"><span class="q">Vorschlag: 1.500 € für Anzeigen</span></div>
<div class="grp">Kundengespräch Lieferzeiten · 12. Nov</div><div class="hit"><span class="q">Erste Erwähnung</span></div></div></div>
<div class="rd"><div class="tb"><span class="btn ghost">Verlauf kopieren</span></div><div class="rdin">
<h1 class="h1">Anzeigenbudget</h1><div class="meta">Verlauf über 3 Meetings, 12. bis 21. Nov. · jeder Schritt mit seiner Stelle; ein Klick öffnet sie</div>
<div style="margin-top:14px;max-width:620px">${thread()}</div>
<div class="note" style="max-width:620px">Sokki ordnet nur nach Datum und nimmt die Entscheidung aus der Liste „Entscheidungen“; Vorschlag und Einwand sind Treffer zum Suchwort. Kein Sprachmodell.</div></div></div>`,
  );
  await shot(page, "A-2-Verlauf");
});

// ---- B: ⌘K anywhere ------------------------------------------------------
const PALETTE_CSS = `#dz .veil{position:absolute;inset:0;background:rgba(0,0,0,.45)}
#dz .pal{position:absolute;left:50%;top:84px;transform:translateX(-50%);width:760px;border-radius:14px;background:#202125;border:1px solid rgba(255,255,255,.1);box-shadow:0 30px 80px rgba(0,0,0,.6);display:flex;flex-direction:column;overflow:hidden}
#dz .pal .top{display:flex;align-items:center;gap:10px;height:54px;padding:0 18px;border-bottom:1px solid rgba(128,128,128,.2);font-size:17px}
#dz .pal .ft{display:flex;gap:16px;align-items:center;height:38px;padding:0 16px;border-top:1px solid rgba(128,128,128,.2);font-size:12px;color:rgba(236,237,239,.5)}`;

test("B results", async ({ page }) => {
  await base(page);
  const hits = HITS.map(
    (h, i) =>
      `<div class="hit${i === 0 ? " sel" : ""}" style="display:grid;grid-template-columns:1fr auto;gap:2px 12px"><span class="q" style="font-size:14px;line-height:20px">${h.q}</span><span class="m" style="text-align:right">${h.m.split(" · ").slice(0, 2).join(" · ")}</span><span class="m">${h.t}${h.m.split(" · ")[2] ? " · " + h.m.split(" · ")[2] : ""}</span><span></span></div>`,
  ).join("");
  await draw(
    page,
    `<div class="veil"></div><div class="pal"><div class="top">${ICON_SEARCH}<span style="flex:1">${Q}<span class="caret"></span></span><span class="kbd">esc</span></div>
<div style="display:flex;gap:6px;padding:10px 14px 4px;flex-wrap:wrap">${filterRow(false).replace(/<\/?div[^>]*>/g, "")}</div>
<div style="padding:4px 8px 8px;display:flex;flex-direction:column;gap:2px">${hits}</div>
<div class="ft"><span><span class="kbd">↑</span> <span class="kbd">↓</span> wählen</span><span><span class="kbd">↵</span> Stelle öffnen</span><span><span class="kbd">⌘↵</span> Verlauf zum Thema</span><span style="flex:1"></span><span><span class="kbd">⌘K</span> von überall in Sokki</span></div></div>`,
    PALETTE_CSS,
  );
  await shot(page, "B-1-Stellen");
});

test("B thread", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="veil"></div><div class="pal"><div class="top">${ICON_SEARCH}<span style="flex:1">Anzeigen Budget</span><span class="tag">Verlauf</span><span class="kbd">esc</span></div>
<div style="padding:18px 26px 6px">${thread(true)}</div>
<div class="ft"><span><span class="kbd">↵</span> Stelle öffnen</span><span><span class="kbd">⌘C</span> Verlauf mit Stellen kopieren</span><span style="flex:1"></span><span><span class="kbd">⌘←</span> zurück zu den Stellen</span></div></div>`,
    PALETTE_CSS,
  );
  await shot(page, "B-2-Verlauf");
});

// ---- C: its own page "Suchen" (folds memory A "Fragen") -----------------
const PAGE_CSS = `#dz .main{position:absolute;left:180px;top:0;right:0;height:748px;background:#17181b;overflow:hidden}
#dz .wrap{width:760px;margin:0 auto;padding:40px 0;display:flex;flex-direction:column;gap:12px}
#dz .pcard{border:1px solid rgba(128,128,128,.22);border-radius:10px;padding:12px 14px;display:flex;flex-direction:column;gap:6px}
#dz .ctx{font-size:13px;line-height:19px;color:rgba(236,237,239,.5)}`;

/** Adds "Suchen ⌘K" on top of the real sidebar, cloned from its Meetings item. */
async function addSearchToNav(page: Page) {
  await page.evaluate(
    (icon) => {
      const items = [
        ...document.querySelectorAll("nav button, nav a"),
      ] as HTMLElement[];
      const meet = items.find((e) => e.textContent?.trim() === "Meetings");
      const diktate = items.find((e) => e.textContent?.trim() === "Diktate");
      if (!meet) return;
      const c = meet.cloneNode(true) as HTMLElement;
      c.querySelector("svg")!.outerHTML = icon;
      const label = [...c.querySelectorAll("*")].find(
        (e) => e.textContent?.trim() === "Meetings" && e.children.length === 0,
      ) as HTMLElement;
      label.textContent = "Suchen";
      const k = document.createElement("span");
      k.textContent = "⌘K";
      k.setAttribute(
        "style",
        "margin-left:auto;display:inline-flex;align-items:center;height:18px;padding:0 5px;border-radius:4px;background:rgba(255,255,255,.12);font-size:11px;font-weight:500;color:rgba(236,237,239,.75)",
      );
      c.appendChild(k);
      c.style.width = "100%";
      if (diktate) c.className = diktate.className; // the active look
      meet.className = items.find(
        (e) => e.textContent?.trim() === "Sprecher",
      )!.className;
      if (diktate) diktate.className = meet.className;
      meet.parentElement!.insertBefore(c, items[0]);
    },
    ICON_SEARCH.replace('width="14" height="14"', 'width="16" height="16"'),
  );
}

test("C results", async ({ page }) => {
  await base(page, "history");
  await addSearchToNav(page);
  const cards = HITS.slice(0, 3)
    .map(
      (h, i) =>
        `<div class="pcard"><div style="display:flex;gap:8px;align-items:baseline"><span style="font-size:13px;font-weight:600">${h.t}</span><span class="m ink3" style="font-size:12px">${h.m}</span><span style="flex:1"></span>${i < 2 ? `<span class="btn ghost" style="height:24px;font-size:12px">▶ Anhören</span>` : ""}<span class="btn ghost" style="height:24px;font-size:12px">Öffnen</span></div>
${i < 2 ? `<div class="ctx">${i === 0 ? "Lena: Wir haben keine eigenen, die alten passen nicht mehr zur Aktion." : "Mara: Und die Bilder?"}</div>` : ""}
<div style="font-size:15px;line-height:22px">${h.q}</div>
${i < 2 ? `<div class="ctx">${i === 0 ? "Du: Gut. Dann entscheiden wir Freitag, ob das ins Budget passt." : "Lena: Das klären wir mit Jonas."}</div>` : ""}</div>`,
    )
    .join("");
  await draw(
    page,
    `<div class="main"><div class="wrap">
<h1 class="h1" style="font-size:28px">Suchen</h1><div class="meta" style="margin-top:-6px">In Meetings, eigenen Notizen und Diktaten. Alles bleibt auf diesem Mac.</div>
<div class="field" style="height:42px;font-size:16px;margin-top:8px">${ICON_SEARCH}<span class="q">${Q}<span class="caret"></span></span><span class="btn ghost" style="height:26px;opacity:.55">Fragen · später</span></div>
<div style="display:flex;gap:6px;flex-wrap:wrap">${filterRow(false).replace(/<\/?div[^>]*>/g, "")}<span style="flex:1"></span><span class="tabs" style="padding:2px"><span class="on" style="padding:2px 9px;font-size:12px">Stellen</span><span style="padding:2px 9px;font-size:12px">Verlauf</span></span></div>
<div class="note">12 Stellen in 5 Quellen · mit dem Satz davor und danach</div>${cards}</div></div>`,
    PAGE_CSS,
  );
  await shot(page, "C-1-Stellen");
});

test("C thread", async ({ page }) => {
  await base(page, "history");
  await addSearchToNav(page);
  await draw(
    page,
    `<div class="main"><div class="wrap">
<h1 class="h1" style="font-size:28px">Suchen</h1><div class="meta" style="margin-top:-6px">In Meetings, eigenen Notizen und Diktaten. Alles bleibt auf diesem Mac.</div>
<div class="field" style="height:42px;font-size:16px;margin-top:8px;border-color:rgba(128,128,128,.3)">${ICON_SEARCH}<span class="q">Anzeigen Budget</span></div>
<div style="display:flex;gap:6px;flex-wrap:wrap">${filterRow(false).replace(/<\/?div[^>]*>/g, "")}<span style="flex:1"></span><span class="tabs" style="padding:2px"><span style="padding:2px 9px;font-size:12px">Stellen</span><span class="on" style="padding:2px 9px;font-size:12px">Verlauf</span></span></div>
<div class="note">Anzeigenbudget · 3 Meetings, 12. bis 21. Nov.</div>
<div style="margin-top:8px">${thread()}</div></div></div>`,
    PAGE_CSS,
  );
  await shot(page, "C-2-Verlauf");
});

// ---- D: menu bar, from any app (folds memory C/D "from anywhere") ---------
const DESK_CSS = `#root{transform:translate(150px,92px) scale(.78);transform-origin:0 0;border-radius:12px;overflow:hidden;box-shadow:0 30px 80px rgba(0,0,0,.55)}
html,body{background:linear-gradient(160deg,#2b3446,#151a24 60%,#1d2331)!important}
#dz .mb{position:absolute;left:0;right:0;top:0;height:28px;background:rgba(30,32,38,.82);backdrop-filter:blur(20px);display:flex;align-items:center;gap:18px;padding:0 14px;font-size:13px}
#dz .menu{position:absolute;top:32px;width:440px;border-radius:12px;background:rgba(38,40,46,.97);border:1px solid rgba(255,255,255,.12);box-shadow:0 24px 60px rgba(0,0,0,.55);padding:8px;display:flex;flex-direction:column;gap:2px}
#dz .mi{height:26px;display:flex;align-items:center;padding:0 10px;border-radius:6px;font-size:13px}
#dz .sep{height:1px;background:rgba(255,255,255,.1);margin:4px 6px}`;

function menubar() {
  return `<div class="mb"><span style="font-weight:700">Mail</span><span>Ablage</span><span>Bearbeiten</span><span>Darstellung</span><span>Postfach</span><span style="flex:1"></span><span style="color:#ecedef;display:flex">${MARK(18)}</span><span>Sa. 29. Nov. 10:41</span></div>`;
}

test("D results", async ({ page }) => {
  await base(page, "meetings", { width: 1440, height: 900 });
  const hits = HITS.slice(0, 4)
    .map(
      (h, i) =>
        `<div class="hit${i === 0 ? " sel" : ""}" style="padding:7px 10px"><span class="q">${h.q}</span><span class="m">${h.t} · ${h.m}</span></div>`,
    )
    .join("");
  await draw(
    page,
    `${menubar()}<div class="menu" style="right:96px">
<div class="field" style="margin:2px">${ICON_SEARCH}<span class="q">${Q}<span class="caret"></span></span><span class="kbd">⌥⌘F</span></div>
<div style="display:flex;gap:6px;padding:6px 4px 2px"><span class="chip on">Alles</span><span class="chip">Diese Woche</span><span class="chip">Person ▾</span></div>
${hits}<div class="mi ink2" style="font-size:12px">Alle 12 Stellen in Sokki zeigen …</div>
<div class="sep"></div><div class="mi">Meeting starten<span style="flex:1"></span><span class="kbd">⌥M</span></div><div class="mi">Sokki öffnen</div><div class="mi">Einstellungen …</div></div>`,
    DESK_CSS,
  );
  await shot(page, "D-1-Stellen");
});

test("D thread", async ({ page }) => {
  await base(page, "meetings", { width: 1440, height: 900 });
  await draw(
    page,
    `${menubar()}<div class="menu" style="right:96px;width:520px">
<div class="field" style="margin:2px;border-color:rgba(128,128,128,.3)">${ICON_SEARCH}<span class="q">Anzeigen Budget</span><span class="tag">Verlauf</span></div>
<div style="padding:12px 12px 2px">${thread(true)}</div>
<div class="sep"></div><div class="mi ink2" style="font-size:12px">In Sokki öffnen<span style="flex:1"></span><span class="kbd">⌘↵</span></div></div>`,
    DESK_CSS,
  );
  await shot(page, "D-2-Verlauf");
});

// ---- shared: the opened passage and "keep this recording" ---------------
test("Z open passage, kept", async ({ page }) => {
  await base(page);
  await draw(page, readerTranscript("will-delete"));
  await shot(page, "Z-1-Stelle-offen");
});

test("Z keep while recording", async ({ page }) => {
  await base(page, "meetings", { width: 1280, height: 800 }, true);
  await draw(
    page,
    `<div class="rd"><div class="tb"></div><div class="rdin"><h1 class="h1">Zoom, 11:51</h1><div class="meta">Heute, 11:51 · Aufnahme läuft · 12:48 · Zoom</div>
<div style="display:flex;align-items:center;gap:10px;padding:12px 14px;border-radius:10px;background:rgba(128,128,128,.12);margin-top:10px;max-width:620px"><span class="sw"></span><div style="display:flex;flex-direction:column;gap:2px"><span style="font-size:14px">Aufnahme dieses Meetings behalten</span><span class="note">Sonst löscht Sokki sie nach dem Verarbeiten (Einstellung: Aufnahmen sofort löschen). Mit Aufnahme spielt jede Stelle ab ihrer Minute.</span></div></div>
<div class="tabs" style="margin-top:12px"><span class="on">Notizen</span><span>Transkript</span></div>
<div style="font-size:15px;line-height:24px;color:rgba(236,237,239,.85)">Rückfragen zum Angebot sammeln<br>Termin für die Abnahme vorschlagen</div></div></div>`,
  );
  await shot(page, "Z-2-Behalten");
});
