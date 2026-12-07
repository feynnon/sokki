import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Four versions of a "Workflows" page (card workflows-page, design
// exploration, not a regression test): what Sokki can set off after a
// meeting, the default "hand my tasks to an agent", a chat that writes new
// workflows, and where else they can run. Each shot is the real main window
// (fake app, invented people and text); the sidebar gets a "Workflows" entry
// and the page is drawn on top.
// Runs only with DESIGN=1:
//   DESIGN=1 SHOT_DIR=… bunx playwright test tests/workflows-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/workflows-versions";
test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

const CSS = `
#dz{position:fixed;inset:0;pointer-events:none;z-index:9999;font-family:ui-sans-serif,system-ui,sans-serif;color:#ecedef;-webkit-font-smoothing:antialiased}
#dz *{box-sizing:border-box}
#dz .page{position:absolute;left:180px;top:0;right:0;height:748px;background:#17181b;overflow:hidden}
#dz .col{position:absolute;left:180px;top:0;width:269px;height:748px;background:rgb(27,28,31);display:flex;flex-direction:column;padding:14px 8px}
#dz .rd{position:absolute;left:449px;top:0;right:0;height:748px;background:#17181b;display:flex;flex-direction:column}
#dz .wrap{width:720px;margin:0 auto;padding:22px 0 0;display:flex;flex-direction:column;gap:14px}
#dz .h1{font-size:26px;font-weight:700;letter-spacing:-.01em;margin:0}
#dz .h2{font-size:13px;font-weight:600;color:rgba(236,237,239,.62);margin:6px 0 0}
#dz .sub{font-size:14px;line-height:20px;color:rgba(236,237,239,.62)}
#dz .meta{font-size:12px;color:rgba(236,237,239,.5);line-height:17px}
#dz .ink2{color:rgba(236,237,239,.62)}
#dz .ink3{color:rgba(236,237,239,.45)}
#dz .card{border-radius:12px;background:rgba(128,128,128,.07);border:1px solid rgba(128,128,128,.22);padding:14px 16px;display:flex;flex-direction:column;gap:8px}
#dz .card.hero{border-color:rgba(138,180,255,.45);background:rgba(53,103,204,.10)}
#dz .row{display:flex;align-items:center;gap:10px}
#dz .grow{flex:1;min-width:0}
#dz .t{font-size:14px;font-weight:600}
#dz .tx{font-size:13px;line-height:19px;color:rgba(236,237,239,.8)}
#dz .btn{height:28px;padding:0 12px;border-radius:7px;background:rgb(57,58,61);font-size:13px;font-weight:500;display:inline-flex;align-items:center;gap:6px;color:#ecedef;white-space:nowrap}
#dz .btn.sm{height:24px;padding:0 9px;font-size:12px}
#dz .btn.ghost{background:rgba(128,128,128,.12);color:rgba(236,237,239,.8)}
#dz .btn.blue{background:#3567cc;color:#fff}
#dz .chip{display:inline-flex;align-items:center;gap:5px;height:22px;padding:0 8px;border-radius:999px;background:rgba(128,128,128,.14);font-size:11.5px;color:rgba(236,237,239,.75);white-space:nowrap}
#dz .chip.blue{background:rgba(138,180,255,.16);color:#bcd3ff}
#dz .chip.ok{background:rgba(80,200,120,.14);color:#9fe0b4}
#dz .chip.warn{background:rgba(255,190,80,.14);color:#f3cf8a}
#dz .sw{width:30px;height:18px;border-radius:9px;background:#3567cc;position:relative;flex-shrink:0}
#dz .sw::after{content:"";position:absolute;right:2px;top:2px;width:14px;height:14px;border-radius:50%;background:#fff}
#dz .sw.off{background:rgba(128,128,128,.4)}
#dz .sw.off::after{right:auto;left:2px}
#dz .ic{width:30px;height:30px;border-radius:8px;display:grid;place-items:center;background:rgba(128,128,128,.14);flex-shrink:0;color:rgba(236,237,239,.85)}
#dz .grid{display:grid;grid-template-columns:1fr 1fr;gap:10px}
#dz .gcard{border-radius:10px;background:rgba(128,128,128,.07);border:1px solid rgba(128,128,128,.18);padding:12px 14px;display:flex;flex-direction:column;gap:6px}
#dz .field{display:flex;align-items:center;gap:10px;min-height:40px;padding:8px 8px 8px 14px;border-radius:12px;background:rgba(128,128,128,.12);border:1px solid rgba(128,128,128,.3);font-size:13.5px}
#dz .field .q{flex:1;color:rgba(236,237,239,.5)}
#dz .send{width:28px;height:28px;border-radius:8px;background:#3567cc;display:grid;place-items:center;color:#fff;flex-shrink:0}
#dz .li{padding:9px 10px;border-radius:8px;display:flex;flex-direction:column;gap:3px}
#dz .li.sel{background:rgba(128,128,128,.2)}
#dz .li .t{font-size:13.5px}
#dz .grp{font-size:12px;color:rgba(236,237,239,.45);padding:12px 10px 4px}
#dz .bubble{align-self:flex-end;max-width:520px;padding:10px 14px;border-radius:14px 14px 4px 14px;background:rgba(53,103,204,.35);font-size:14px;line-height:20px}
#dz .say{font-size:14px;line-height:21px;color:rgba(236,237,239,.88);max-width:620px}
#dz .who{font-size:12px;font-weight:600;color:rgba(236,237,239,.55);display:flex;align-items:center;gap:6px}
#dz .kv{display:grid;grid-template-columns:110px 1fr;gap:7px 12px;font-size:13px;line-height:18px}
#dz .kv .k{color:rgba(236,237,239,.5)}
#dz .step{display:grid;grid-template-columns:22px 1fr;gap:12px}
#dz .rail{display:flex;flex-direction:column;align-items:center}
#dz .dot{width:12px;height:12px;border-radius:50%;margin-top:9px;border:2px solid rgba(236,237,239,.45);background:#17181b}
#dz .dot.on{border-color:#8ab4ff;background:#8ab4ff}
#dz .dot.me{border-color:#9fe0b4;background:#9fe0b4}
#dz .ln{flex:1;width:2px;background:rgba(128,128,128,.3);margin-top:3px}
#dz .lab{font-size:11px;font-weight:600;letter-spacing:.04em;text-transform:uppercase;color:rgba(236,237,239,.5)}
#dz .hint{display:flex;gap:10px;align-items:flex-start;font-size:12.5px;line-height:18px;color:rgba(236,237,239,.6)}
#dz .sep{height:1px;background:rgba(128,128,128,.2)}
#dz .badge{display:inline-grid;place-items:center;min-width:18px;height:18px;padding:0 5px;border-radius:9px;background:#3567cc;color:#fff;font-size:11px;font-weight:600}
#dz .sel-a{position:absolute;inset:0}
`;

const svg = (body: string, s = 16) =>
  `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
// lucide icons
const I = {
  workflow: svg(
    `<rect width="8" height="8" x="3" y="3" rx="2"/><path d="M7 11v4a2 2 0 0 0 2 2h4"/><rect width="8" height="8" x="13" y="13" rx="2"/>`,
  ),
  bot: svg(
    `<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>`,
  ),
  mail: svg(
    `<rect width="20" height="16" x="2" y="4" rx="2"/><path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"/>`,
  ),
  slack: svg(
    `<path d="M14 10V4.5a1.5 1.5 0 0 1 3 0V10z"/><path d="M10 14v5.5a1.5 1.5 0 0 1-3 0V14z"/><path d="M14 14h5.5a1.5 1.5 0 0 1 0 3H14z"/><path d="M10 10H4.5a1.5 1.5 0 0 1 0-3H10z"/>`,
  ),
  check: svg(
    `<path d="M21 10.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h12.5"/><path d="m9 11 3 3L22 4"/>`,
  ),
  cal: svg(
    `<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/>`,
  ),
  cloud: svg(`<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/>`),
  users: svg(
    `<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>`,
  ),
  up: svg(`<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>`, 15),
  term: svg(`<path d="m4 17 6-6-6-6"/><path d="M12 19h8"/>`),
  spark: svg(
    `<path d="M9.94 14.06 4 20"/><path d="m14.5 4.5 5 5"/><path d="M12 2v2"/><path d="M2 12h2"/><path d="m4.9 4.9 1.4 1.4"/><path d="M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0z"/>`,
  ),
  lock: svg(
    `<rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>`,
    13,
  ),
  doc: svg(
    `<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>`,
  ),
  crm: svg(`<path d="M3 3v18h18"/><path d="m19 9-5 5-4-4-3 3"/>`),
  plus: svg(`<path d="M5 12h14"/><path d="M12 5v14"/>`, 14),
};

// ---- invented content ------------------------------------------------------
const WAITING = [
  {
    ic: I.mail,
    t: "Mail an Druckerei Kranich: Angebot für 500 Plakate",
    m: "Herbstaktion planen · heute 10:00 · vorbereitet von Claude Code",
    go: "Senden",
  },
  {
    ic: I.doc,
    t: "Budget-Übersicht für Lena (Tabelle, 2 Varianten)",
    m: "Herbstaktion planen · heute 10:00 · vorbereitet von Claude Code",
    go: "An Lena senden",
  },
];

const EXAMPLES = [
  {
    ic: I.mail,
    t: "Notizen an alle per Mail",
    tx: "Nach jedem Meeting an alle, die gesprochen haben.",
    on: "an",
  },
  {
    ic: I.slack,
    t: "Notizen in den Slack-Huddle",
    tx: "Zusammenfassung in den Thread des Huddles.",
    on: "Slack verbinden",
  },
  {
    ic: I.check,
    t: "Aufgaben in Erinnerungen",
    tx: "Deine Aufgaben als Erinnerungen, Liste „Sokki“.",
    on: "Einschalten",
  },
  {
    ic: I.cal,
    t: "Wochenrückblick am Freitag",
    tx: "Entscheidungen und offene Aufgaben der Woche.",
    on: "Einschalten",
  },
  {
    ic: I.cloud,
    t: "Notizen zum Team",
    tx: "In euren Drive-Ordner, Notion oder ein Git-Repo.",
    on: "Mit Chat einrichten",
  },
  {
    ic: I.crm,
    t: "Kundengespräch ins CRM",
    tx: "Aufgaben und nächster Termin in HubSpot oder Pipedrive.",
    on: "Mit Chat einrichten",
  },
];

function exampleGrid(n = 6) {
  return `<div class="grid">${EXAMPLES.slice(0, n)
    .map(
      (
        e,
      ) => `<div class="gcard"><div class="row"><span class="ic">${e.ic}</span><div class="grow"><div class="t" style="font-size:13.5px">${e.t}</div><div class="meta">${e.tx}</div></div></div>
<div class="row" style="justify-content:flex-end">${
        e.on === "an"
          ? `<span class="meta">An</span><span class="sw"></span>`
          : `<span class="btn sm ${e.on === "Einschalten" ? "" : "ghost"}">${e.on}</span>`
      }</div></div>`,
    )
    .join("")}</div>`;
}

function waitingRows(compact = false) {
  return WAITING.map(
    (w) =>
      `<div class="row" style="padding:${compact ? "8px 0" : "10px 0"};border-top:1px solid rgba(128,128,128,.16)"><span class="ic">${w.ic}</span><div class="grow"><div class="t" style="font-size:13.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${w.t}</div><div class="meta">${w.m}</div></div><span class="btn sm ghost">Ansehen</span><span class="btn sm blue">${w.go}</span></div>`,
  ).join("");
}

const AGENT_PICK = `<span class="btn sm ghost">${I.term} Claude Code · dein Abo ▾</span>`;

function chatField(placeholder: string) {
  return `<div class="field"><span class="q">${placeholder}</span><span class="send">${I.up}</span></div>`;
}

const ELSEWHERE = `<div class="hint"><span style="margin-top:1px">${I.spark}</span><span><b style="color:#ecedef;font-weight:600">Lieber in deinem eigenen KI-Tool?</b> Claude Code, Codex, OpenCode und jedes Tool mit Zugriff auf deinen Mac können Workflows bauen: Sokki legt ihnen seinen Skill hin, dann kennen sie alle Meetings, Aufgaben und Ereignisse. <span style="color:#8ab4ff">Skill installieren</span></span></div>`;

// ---- helpers -------------------------------------------------------------
async function base(page: Page) {
  await open(page, { lang: "de", theme: "dark", section: "coach" });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.waitForTimeout(700);
  await page.addStyleTag({ content: CSS });
  // A "Workflows" entry under Coach, lit; Coach dimmed like its neighbours.
  await page.evaluate((icon) => {
    const btns = [...document.querySelectorAll("nav button")];
    const coach = btns.find((b) => b.textContent?.trim() === "Coach");
    const other = btns.find((b) => b.textContent?.trim() === "Wörterbuch");
    if (!coach || !other) throw new Error("sidebar not found");
    const wf = coach.cloneNode(true) as HTMLElement;
    wf.querySelector("svg")!.outerHTML = icon.replace(
      "<svg ",
      '<svg class="shrink-0" ',
    );
    wf.querySelector("span")!.textContent = "Workflows";
    coach.className = other.className;
    coach.removeAttribute("aria-current");
    coach.after(wf);
  }, I.workflow);
}

async function draw(page: Page, html: string) {
  await page.evaluate((h) => {
    const d = document.createElement("div");
    d.id = "dz";
    d.innerHTML = h;
    document.body.appendChild(d);
  }, html);
  await page.waitForTimeout(150);
}

const shot = (page: Page, name: string) =>
  page.screenshot({ path: `${OUT}/${name}.png` });

// ---- A (Empfehlung): one page — the default on top, what waits for you,
// examples as cards, a chat field at the bottom -----------------------------
const DEFAULT_CARD = (on: boolean) => `<div class="card hero">
<div class="row"><span class="ic" style="background:rgba(138,180,255,.18);color:#bcd3ff">${I.bot}</span><div class="grow"><div class="row" style="gap:8px"><span class="t" style="font-size:15px">Aufgaben abarbeiten lassen</span><span class="chip blue">Standard</span></div>
<div class="tx">Nach jedem Meeting gibt Sokki deine Aufgaben an deinen KI-Agenten. Er erledigt sie so weit es geht: Mails vorbereiten, Dokumente schreiben, Termine vorschlagen. Du gibst nur noch frei.</div></div>
<span class="sw${on ? "" : " off"}"></span></div>
<div class="row" style="padding-left:40px">${AGENT_PICK}<span class="meta">Die Notiz geht an Anthropic. Gesendet wird erst nach deiner Freigabe.</span></div></div>`;

test("A top", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="page"><div class="wrap">
<div><h1 class="h1">Workflows</h1><div class="sub" style="margin-top:4px">Was nach einem Meeting von selbst passiert.</div></div>
${DEFAULT_CARD(true)}
<div class="card" style="gap:0;padding-bottom:6px"><div class="row" style="padding-bottom:8px"><span class="t">Wartet auf dich</span><span class="badge">2</span><span class="grow"></span><span class="meta">Aus 1 Meeting · 3 Aufgaben, 1 ganz erledigt</span></div>${waitingRows(true)}</div>
<div class="h2">Beispiele</div>
${exampleGrid(4)}
</div>
<div style="position:absolute;left:0;right:0;bottom:0;padding:12px 0 16px;background:linear-gradient(transparent,#17181b 30%)"><div style="width:720px;margin:0 auto;display:flex;flex-direction:column;gap:8px">${chatField("Neuen Workflow beschreiben, z. B. „Nach Kundengesprächen einen Eintrag in HubSpot“")}<div class="meta" style="padding-left:4px">Claude Code schreibt ihn für dich und probiert ihn an einem erfundenen Meeting aus.</div></div></div></div>`,
  );
  await shot(page, "A-1-Workflows");
});

test("A scrolled", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="page"><div class="wrap" style="padding-top:0;margin-top:-118px">
<div class="h2">Beispiele</div>
${exampleGrid(6)}
<div class="h2" style="margin-top:10px">Deine Daten, wohin du willst</div>
<div class="card"><div class="row"><span class="ic">${I.users}</span><div class="grow"><div class="t" style="font-size:13.5px">Zum Team oder in die Cloud</div><div class="meta">Ein Workflow kann Notizen und Aufgaben in euren Drive-Ordner, nach Notion, in ein Git-Repo oder an n8n und Zapier schicken. Nur was du einrichtest, verlässt den Mac.</div></div></div></div>
${ELSEWHERE}
<div class="hint"><span style="margin-top:1px">${I.term}</span><span>Workflows liegen als Textdatei in <span style="font-family:ui-monospace,monospace;font-size:12px">~/.config/sokki/hooks.toml</span>. Für Entwickler: <span style="color:#8ab4ff">So funktionieren Hooks</span></span></div>
</div>
<div style="position:absolute;left:0;right:0;bottom:0;padding:12px 0 16px;background:linear-gradient(transparent,#17181b 30%)"><div style="width:720px;margin:0 auto">${chatField("Neuen Workflow beschreiben …")}</div></div></div>`,
  );
  await shot(page, "A-2-Beispiele");
});

// ---- B: chat first — the page is a conversation; the list shows what runs --
function workflowList(sel: number) {
  const active = [
    [
      "Aufgaben abarbeiten lassen",
      "Claude Code · nach jedem Meeting",
      "2 warten",
    ],
    ["Notizen an alle per Mail", "nach jedem Meeting", ""],
    ["Wochenrückblick", "freitags 17:00", ""],
  ];
  const ideas = [
    "Notizen in den Slack-Huddle",
    "Aufgaben in Erinnerungen",
    "Notizen zum Team",
    "Kundengespräch ins CRM",
  ];
  return `<div class="col"><div class="row" style="padding:2px 10px 6px"><span style="font-size:18px;font-weight:600">Workflows</span><span class="grow"></span><span class="btn sm ghost">${I.plus} Neu</span></div>
<div class="grp">Aktiv</div>${active
    .map(
      (a, i) =>
        `<div class="li${i === sel ? " sel" : ""}"><div class="row" style="gap:6px"><span class="t">${a[0]}</span>${a[2] ? `<span class="grow"></span><span class="badge">2</span>` : ""}</div><span class="meta">${a[1]}</span></div>`,
    )
    .join("")}
<div class="grp">Ideen</div>${ideas.map((t) => `<div class="li"><span class="t ink2" style="font-weight:400">${t}</span></div>`).join("")}
<div style="flex:1"></div><div class="meta" style="padding:0 10px">Workflows laufen auf deinem Mac. Nur was ein Workflow verschickt, verlässt ihn.</div></div>`;
}

test("B chat", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `${workflowList(-1)}<div class="rd"><div style="flex:1;padding:28px 48px 0;display:flex;flex-direction:column;gap:14px;overflow:hidden">
<div class="bubble">Nach jedem Kundengespräch: Aufgaben und den nächsten Termin in unser HubSpot eintragen.</div>
<div class="who">${I.term} Claude Code · dein Abo</div>
<div class="say">Erledigt. Ich habe den Workflow geschrieben und an einem erfundenen Meeting ausprobiert. Kundengespräche erkenne ich an Teilnehmern außerhalb von <i>beispiel.de</i>.</div>
<div class="card" style="max-width:600px"><div class="row"><span class="ic">${I.crm}</span><span class="t grow">Kundengespräch ins CRM</span><span class="chip ok">Probe lief · 14 s</span></div>
<div class="kv"><span class="k">Wenn</span><span>die Notiz eines Meetings fertig ist, mit jemandem außerhalb von beispiel.de</span>
<span class="k">Dann</span><span>trägt Claude Code Aufgaben und den nächsten Termin beim Kontakt in HubSpot ein</span>
<span class="k">Probe</span><span>3 Einträge vorbereitet, nichts gesendet</span>
<span class="k">Daten gehen an</span><span>Anthropic, HubSpot</span></div>
<div class="row" style="justify-content:flex-end;gap:8px;padding-top:4px"><span class="btn sm ghost">Probe ansehen</span><span class="btn sm blue">Einschalten</span></div></div>
<div class="say ink2" style="font-size:13px">HubSpot braucht einmal deine Anmeldung; ich öffne sie, wenn du einschaltest.</div>
</div>
<div style="padding:12px 48px 16px;display:flex;flex-direction:column;gap:8px"><div class="row" style="gap:6px"><span class="chip">Aufgaben abarbeiten lassen</span><span class="chip">Notizen zum Team</span><span class="chip">Wochenrückblick</span></div>${chatField("Was soll nach deinen Meetings passieren?")}<div class="meta">Läuft mit Claude Code aus deinem Abo · auch mit Codex oder OpenCode</div></div></div>`,
  );
  await shot(page, "B-1-Chat");
});

test("B empty", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `${workflowList(-1)}<div class="rd"><div style="flex:1;display:flex;flex-direction:column;justify-content:center;padding:0 64px;gap:16px">
<h1 class="h1" style="font-size:24px">Was soll nach deinen Meetings passieren?</h1>
<div class="sub">Sokki kann nach jedem Meeting, Diktat oder zu einer Uhrzeit deine eigenen Programme starten. Beschreib es, Claude Code baut es.</div>
<div class="grid" style="max-width:640px">${[
      [I.bot, "Meine Aufgaben abarbeiten, ich gebe nur frei"],
      [I.users, "Notizen in unseren Team-Ordner legen"],
      [I.cal, "Freitags die Woche zusammenfassen"],
      [I.crm, "Kundengespräche ins CRM eintragen"],
    ]
      .map(
        ([i, t]) =>
          `<div class="gcard" style="flex-direction:row;align-items:center;gap:10px"><span class="ic">${i}</span><span class="tx">${t}</span></div>`,
      )
      .join("")}</div>
${ELSEWHERE}</div>
<div style="padding:12px 48px 16px">${chatField("Beschreib deinen Workflow …")}</div></div>`,
  );
  await shot(page, "B-2-Leer");
});

// ---- C: list and detail, like Coach — a workflow as Wenn → Dann → Freigabe --
test("C detail", async ({ page }) => {
  await base(page);
  const step = (dot: string, lab: string, body: string, last = false) =>
    `<div class="step"><div class="rail"><span class="dot ${dot}"></span>${last ? "" : '<span class="ln"></span>'}</div><div style="padding:4px 0 16px;display:flex;flex-direction:column;gap:6px"><span class="lab">${lab}</span>${body}</div></div>`;
  await draw(
    page,
    `${workflowList(0)}<div class="rd"><div style="flex:1;padding:36px 48px 0;display:flex;flex-direction:column;gap:12px;overflow:hidden">
<div class="row"><h1 class="h1 grow">Aufgaben abarbeiten lassen</h1><span class="meta">An</span><span class="sw"></span></div>
<div class="sub" style="margin-top:-6px">Standard-Workflow · läuft seit 28. Nov. · 9 Meetings</div>
<div style="margin-top:6px">
${step("on", "Wenn", `<span class="tx">die Notiz eines Meetings fertig ist und dort Aufgaben für dich stehen</span>`)}
${step("on", "Dann", `<span class="tx">bekommt dein Agent Notiz und Aufgaben und erledigt sie so weit es geht. Er darf lesen, schreiben und vorbereiten, aber nichts senden.</span><div class="row">${AGENT_PICK}<span class="meta">Die Notiz geht an Anthropic.</span></div>`)}
${step("me", "Du gibst frei", `<span class="tx">Erst nach deinem Klick sendet Sokki Mails, trägt Termine ein oder teilt Dateien.</span>`, true)}
</div>
<div class="card" style="gap:0;padding-bottom:6px"><div class="row" style="padding-bottom:8px"><span class="t">Wartet auf dich</span><span class="badge">2</span><span class="grow"></span><span class="meta">Letzter Lauf: heute 10:42 · 2 Min.</span></div>${waitingRows(true)}</div>
</div>
<div style="padding:12px 48px 16px">${chatField("Ändern, z. B. „Nur bei Meetings mit Kunden“")}</div></div>`,
  );
  await shot(page, "C-1-Liste-Detail");
});

// ---- D: one flow "after every meeting" with switches; add a step by chat --
test("D flow", async ({ page }) => {
  await base(page);
  const node = (
    dot: string,
    icon: string,
    title: string,
    sub: string,
    right: string,
    hero = false,
    last = false,
  ) =>
    `<div class="step"><div class="rail"><span class="dot ${dot}" style="margin-top:20px"></span>${last ? "" : '<span class="ln"></span>'}</div>
<div style="padding:0 0 10px"><div class="card${hero ? " hero" : ""}" style="padding:10px 14px;flex-direction:row;align-items:center;gap:12px"><span class="ic">${icon}</span><div class="grow"><div class="row" style="gap:8px"><span class="t" style="font-size:13.5px">${title}</span>${hero ? '<span class="chip blue">Standard</span>' : ""}</div><div class="meta">${sub}</div></div>${right}</div></div></div>`;
  await draw(
    page,
    `<div class="page"><div style="display:grid;grid-template-columns:1fr 300px;gap:40px;padding:22px 48px 0;height:100%">
<div style="display:flex;flex-direction:column;gap:12px;min-width:0">
<div><h1 class="h1">Nach jedem Meeting</h1><div class="sub" style="margin-top:4px">Sokki schreibt die Notiz. Was danach passiert, schaltest du hier an.</div></div>
<div>
${node("on", I.doc, "Notiz fertig", "Zusammenfassung, Aufgaben, Entscheidungen, Transkript", `<span class="meta">immer</span>`)}
${node("on", I.mail, "An alle mailen", "an alle, die gesprochen haben · aus deinem Gmail", `<span class="sw"></span>`)}
${node("", I.slack, "In den Slack-Huddle posten", "nur nach Huddles", `<span class="btn sm ghost">Slack verbinden</span>`)}
${node("on", I.bot, "Aufgaben abarbeiten lassen", "Claude Code erledigt deine Aufgaben bis zur Freigabe · Notiz geht an Anthropic", `<span class="sw"></span>`, true)}
${node("", I.check, "Aufgaben in Erinnerungen", "Liste „Sokki“", `<span class="sw off"></span>`)}
${node("me", I.users, "Du gibst frei", "2 Dinge warten: Mail an Druckerei Kranich, Budget-Übersicht", `<span class="btn sm blue">Ansehen</span>`, false, true)}
</div>
<div class="field" style="margin-top:2px"><span style="color:#8ab4ff">${I.plus}</span><span class="q">Schritt hinzufügen: beschreib ihn, Claude Code baut ihn</span><span class="send">${I.up}</span></div>
</div>
<div style="display:flex;flex-direction:column;gap:14px;padding-top:70px">
<div class="card" style="gap:6px"><span class="lab">Auch zu anderen Zeiten</span><div class="tx">Freitag 17:00 · Wochenrückblick <span class="sw" style="display:inline-block;vertical-align:middle;margin-left:6px;transform:scale(.85)"></span></div><div class="tx ink2">Nach einem Diktat · beim Start eines Meetings</div></div>
<div class="card" style="gap:6px"><span class="lab">Wohin deine Daten gehen</span><div class="tx ink2">Ein Schritt kann Notizen zum Team schicken: Drive, Notion, ein Git-Repo, n8n oder Zapier. Sonst bleibt alles auf dem Mac.</div></div>
<div class="card" style="gap:6px"><span class="lab">In deinem KI-Tool</span><div class="tx ink2">Claude Code, Codex oder OpenCode bauen Schritte auch selbst, mit Sokkis Skill.</div><span class="btn sm ghost" style="align-self:flex-start">Skill installieren</span></div>
</div></div></div>`,
  );
  await shot(page, "D-1-Ablauf");
});

// ---- shared by all: approving what the agent prepared ----------------------
test("Z approve", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="page"><div class="wrap" style="width:760px;gap:12px">
<div class="meta" style="margin-top:6px">Workflows › Wartet auf dich</div>
<div class="row"><h1 class="h1 grow" style="font-size:22px">Mail an Druckerei Kranich</h1><span class="btn ghost">Verwerfen</span><span class="btn blue">Senden</span></div>
<div class="meta">Aufgabe aus „Herbstaktion planen“, 14:12: <i>„Ich frag bei der Druckerei nach einem Angebot für die Plakate.“</i> · vorbereitet von Claude Code in 1:48 Min.</div>
<div class="card" style="gap:10px"><div class="kv"><span class="k">An</span><span>angebote@druckerei-kranich.example</span><span class="k">Von</span><span>dir, über Gmail</span><span class="k">Betreff</span><span>Angebot: 500 Plakate A2 für die Herbstaktion</span></div><div class="sep"></div>
<div class="tx" style="font-size:14px;line-height:22px">Hallo zusammen,<br><br>für unsere Herbstaktion brauchen wir 500 Plakate in A2, vierfarbig, auf 135 g Bilderdruck. Liefertermin wäre der 15. Januar. Könnt ihr uns bis Freitag ein Angebot schicken, gern mit einer Variante für 1.000 Stück?<br><br>Viele Grüße</div></div>
<div class="card" style="gap:6px"><span class="lab">Was Claude Code getan hat</span><div class="tx">Adresse aus deiner letzten Mail an die Druckerei · Format und Menge aus dem Meeting (12:40, 14:12) · nichts gesendet</div><span class="meta">Log ansehen</span></div>
<div class="row meta">${I.lock}<span>Erst „Senden“ schickt die Mail ab. Ein Workflow kann Mails nur vorbereiten.</span></div>
</div></div>`,
  );
  await shot(page, "Z-1-Freigabe");
});

// ==== Round 2 (Robin 2.12.): D as the overview of every hook and workflow,
// B's right side as the way to make a new one. Four ways to put them together.

const node = (o: {
  dot?: string;
  icon: string;
  title: string;
  sub: string;
  right: string;
  tag?: string;
  hero?: boolean;
  last?: boolean;
  draft?: boolean;
}) =>
  `<div class="step"><div class="rail"><span class="dot ${o.dot ?? ""}" style="margin-top:17px${o.draft ? ";border-style:dashed;border-color:#8ab4ff" : ""}"></span>${o.last ? "" : '<span class="ln"></span>'}</div>
<div style="padding:0 0 8px"><div class="card${o.hero ? " hero" : ""}" style="padding:8px 12px;flex-direction:row;align-items:center;gap:12px${o.draft ? ";border:1px dashed rgba(138,180,255,.7);background:rgba(53,103,204,.08)" : ""}"><span class="ic" style="width:28px;height:28px">${o.icon}</span><div class="grow"><div class="row" style="gap:8px"><span class="t" style="font-size:13.5px">${o.title}</span>${o.tag ?? ""}</div><div class="meta" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${o.sub}</div></div>${o.right}</div></div></div>`;

const OWN = `<span class="chip" style="height:18px;font-size:11px">eigener Hook</span>`;
const STD = `<span class="chip blue" style="height:18px;font-size:11px">Standard</span>`;
const NEW = `<span class="chip blue" style="height:18px;font-size:11px">Entwurf</span>`;
const OK = (t: string) =>
  `<span class="meta" style="color:#9fe0b4">✓ ${t}</span>`;

function groupHead(t: string, sub = "") {
  return `<div class="row" style="margin:10px 0 6px"><span class="lab">${t}</span>${sub ? `<span class="meta">${sub}</span>` : ""}</div>`;
}

/** D, grown into the overview of everything Sokki runs on its own: built-in
 *  steps, the default, and the person's own hooks from hooks.toml. */
function overview(
  opts: { draft?: boolean; narrow?: boolean; inline?: string } = {},
) {
  const sw = `<span class="sw"></span>`;
  const meeting = [
    node({
      dot: "on",
      icon: I.doc,
      title: "Notiz fertig",
      sub: "Zusammenfassung, Aufgaben, Entscheidungen, Transkript",
      right: `<span class="meta">immer</span>`,
    }),
    node({
      dot: "on",
      icon: I.mail,
      title: "An alle mailen",
      sub: "an alle, die gesprochen haben · aus deinem Gmail",
      right: sw,
    }),
    node({
      dot: "on",
      icon: I.bot,
      title: "Aufgaben abarbeiten lassen",
      tag: STD,
      sub: "Claude Code erledigt deine Aufgaben bis zur Freigabe · Notiz geht an Anthropic",
      right: `<span class="badge">2</span>${sw}`,
      hero: true,
    }),
    node({
      dot: "on",
      icon: I.term,
      title: "notes-to-git",
      tag: OWN,
      sub: "./notes-to-git.sh · Notizen-Ordner in Git",
      right: `${OK("vor 2 Std.")}${sw}`,
    }),
    ...(opts.draft
      ? [
          node({
            dot: "",
            draft: true,
            icon: I.crm,
            title: "Kundengespräch ins CRM",
            tag: NEW,
            sub: "nur mit Leuten außerhalb von beispiel.de · Claude Code → HubSpot",
            right: `<span class="meta">noch aus</span>`,
          }),
        ]
      : []),
    ...(opts.inline ? [opts.inline] : []),
    node({
      dot: "me",
      icon: I.users,
      title: "Du gibst frei",
      sub: "Mail an Druckerei Kranich, Budget-Übersicht",
      right: `<span class="btn sm blue">Ansehen</span>`,
      last: true,
    }),
  ].join("");
  const other = `${groupHead("Beim Start eines Meetings")}
${node({ dot: "on", icon: I.slack, title: "slack-status-on", tag: OWN, sub: "Slack-Status „Im Call“ · zurück mit slack-status-off", right: `${OK("heute 10:00")}${sw}`, last: true })}
${groupHead("Freitags 17:00")}
${node({ dot: "on", icon: I.cal, title: "Wochenrückblick", sub: "Entscheidungen und offene Aufgaben der Woche", right: sw, last: true })}`;
  return `<div style="display:flex;flex-direction:column;min-width:0">
<div class="row" style="align-items:flex-end"><div class="grow"><h1 class="h1">Workflows</h1><div class="sub" style="margin-top:4px">Was Sokki von selbst tut. Deine eigenen Hooks aus hooks.toml stehen hier auch.</div></div><span class="btn blue">${I.plus} Neuer Workflow</span></div>
${groupHead("Nach jedem Meeting")}
${meeting}
${opts.narrow ? "" : other}
</div>`;
}

const page2 = (inner: string) =>
  `<div class="page"><div style="padding:22px 48px 0;height:100%">${inner}</div></div>`;

// The create view = B's right side, now with "‹ Workflows" and the result
// card saying where the new workflow goes in the overview.
const SUGGEST = `<div class="grid" style="max-width:640px">${[
  [I.bot, "Meine Aufgaben abarbeiten, ich gebe nur frei"],
  [I.users, "Notizen in unseren Team-Ordner legen"],
  [I.cal, "Freitags die Woche zusammenfassen"],
  [I.crm, "Kundengespräche ins CRM eintragen"],
]
  .map(
    ([i, t]) =>
      `<div class="gcard" style="flex-direction:row;align-items:center;gap:10px"><span class="ic">${i}</span><span class="tx">${t}</span></div>`,
  )
  .join("")}</div>`;

const RESULT = (
  compact = false,
) => `<div class="bubble">Nach jedem Kundengespräch: Aufgaben und den nächsten Termin in unser HubSpot eintragen.</div>
<div class="who">${I.term} Claude Code · dein Abo</div>
<div class="say"${compact ? ' style="font-size:13px;line-height:19px"' : ""}>Fertig und an einem erfundenen Meeting ausprobiert. Kundengespräche erkenne ich an Leuten außerhalb von <i>beispiel.de</i>.</div>
<div class="card" style="max-width:600px;${compact ? "padding:12px" : ""}"><div class="row"><span class="ic">${I.crm}</span><span class="t grow">Kundengespräch ins CRM</span><span class="chip ok">Probe lief · 14 s</span></div>
<div class="kv"${compact ? ' style="grid-template-columns:86px 1fr;font-size:12.5px"' : ""}><span class="k">Wenn</span><span>die Notiz fertig ist, mit jemandem außerhalb von beispiel.de</span>
<span class="k">Dann</span><span>trägt Claude Code Aufgaben und nächsten Termin in HubSpot ein</span>
<span class="k">Steht in</span><span>Nach jedem Meeting, nach notes-to-git</span>
<span class="k">Daten an</span><span>Anthropic, HubSpot</span></div>
<div class="row" style="justify-content:flex-end;gap:8px;padding-top:4px"><span class="btn sm ghost">Probe ansehen</span><span class="btn sm blue">Einschalten</span></div></div>`;

const EMPTY = `<h1 class="h1" style="font-size:24px">Was soll Sokki von selbst tun?</h1>
<div class="sub">Nach einem Meeting, einem Diktat oder zu einer Uhrzeit. Beschreib es, Claude Code baut es und probiert es an einem erfundenen Meeting aus.</div>
${SUGGEST}
${ELSEWHERE}`;

// ---- E1 (Empfehlung): "Neuer Workflow" opens B's view in place of the
// overview; back with "‹ Workflows". ------------------------------------------
test("E1 overview", async ({ page }) => {
  await base(page);
  await draw(
    page,
    page2(`<div style="max-width:760px;margin:0 auto">${overview()}</div>`),
  );
  await shot(page, "E-0-Uebersicht");
});

test("E1 new", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="page" style="display:flex;flex-direction:column"><div style="padding:18px 48px 0" class="meta"><span style="color:#8ab4ff">‹ Workflows</span></div>
<div style="flex:1;display:flex;flex-direction:column;justify-content:center;padding:0 64px;gap:16px;max-width:900px;margin:0 auto">${EMPTY}</div>
<div style="padding:12px 0 16px;width:772px;margin:0 auto">${chatField("Beschreib deinen Workflow …")}</div></div>`,
  );
  await shot(page, "E1-1-Neu");
});

test("E1 result", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="page" style="display:flex;flex-direction:column"><div style="padding:18px 48px 0" class="meta"><span style="color:#8ab4ff">‹ Workflows</span></div>
<div style="flex:1;padding:16px 0 0;width:772px;margin:0 auto;display:flex;flex-direction:column;gap:14px;overflow:hidden">${RESULT()}</div>
<div style="padding:12px 0 16px;width:772px;margin:0 auto">${chatField("Ändern oder etwas Neues beschreiben …")}</div></div>`,
  );
  await shot(page, "E1-2-Ergebnis");
});

// ---- E2: the chat as a panel beside the overview; the new workflow shows up
// in the flow as a dashed draft while you talk. --------------------------------
test("E2 panel", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `<div class="page"><div style="display:grid;grid-template-columns:1fr 400px;height:100%">
<div style="padding:22px 32px 0 40px;overflow:hidden">${overview({ draft: true })}</div>
<div style="border-left:1px solid rgba(128,128,128,.2);background:rgb(27,28,31);display:flex;flex-direction:column"><div class="row" style="padding:16px 18px 6px"><span class="t grow">Neuer Workflow</span><span class="meta">✕</span></div>
<div style="flex:1;padding:8px 18px;display:flex;flex-direction:column;gap:12px;overflow:hidden">${RESULT(true)}</div>
<div style="padding:10px 18px 16px">${chatField("Ändern …")}</div></div></div></div>`,
  );
  await shot(page, "E2-1-Seitenleiste");
});

// ---- E3: the chat as a sheet over the dimmed overview. ----------------------
test("E3 sheet", async ({ page }) => {
  await base(page);
  await draw(
    page,
    `${page2(`<div style="max-width:760px;margin:0 auto">${overview()}</div>`)}
<div style="position:absolute;left:180px;top:0;right:0;height:748px;background:rgba(0,0,0,.55)"></div>
<div style="position:absolute;left:calc(180px + 50% - 90px - 380px);width:760px;top:56px;height:640px;border-radius:16px;background:#1d1f23;border:1px solid rgba(255,255,255,.12);box-shadow:0 30px 80px rgba(0,0,0,.6);display:flex;flex-direction:column">
<div class="row" style="padding:16px 20px 4px"><span class="t grow" style="font-size:15px">Neuer Workflow</span><span class="meta">✕</span></div>
<div style="flex:1;padding:10px 24px;display:flex;flex-direction:column;gap:14px;overflow:hidden">${RESULT()}</div>
<div style="padding:10px 24px 18px">${chatField("Ändern oder etwas Neues beschreiben …")}</div></div>`,
  );
  await shot(page, "E3-1-Blatt");
});

// ---- E4: inline — "+ Schritt" at the spot in the flow opens B's chat right
// there, so the new step is born where it will run. ---------------------------
test("E4 inline", async ({ page }) => {
  await base(page);
  const inline = `<div class="step"><div class="rail"><span class="dot" style="margin-top:17px;border-style:dashed;border-color:#8ab4ff"></span><span class="ln"></span></div>
<div style="padding:0 0 8px"><div class="card" style="border:1px dashed rgba(138,180,255,.7);background:rgba(53,103,204,.06);gap:10px;padding:12px 14px">
<div class="bubble" style="max-width:440px;font-size:13px;line-height:18px">Nach Kundengesprächen: Aufgaben und nächsten Termin in HubSpot.</div>
<div class="who">${I.term} Claude Code · dein Abo</div>
<div class="say" style="font-size:13px;line-height:19px">Fertig, Probe lief in 14 s: 3 Einträge vorbereitet, nichts gesendet. Kundengespräch = jemand außerhalb von <i>beispiel.de</i>. Daten gehen an Anthropic und HubSpot.</div>
<div class="row" style="gap:8px"><div class="field grow" style="min-height:34px;padding:4px 6px 4px 12px"><span class="q">Ändern …</span><span class="send" style="width:24px;height:24px">${I.up}</span></div><span class="btn sm ghost">Probe ansehen</span><span class="btn sm blue">Einschalten</span></div>
</div></div></div>`;
  await draw(
    page,
    page2(
      `<div style="max-width:760px;margin:0 auto">${overview({ narrow: true, inline })}</div>`,
    ),
  );
  await shot(page, "E4-1-Im-Ablauf");
});
