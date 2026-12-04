import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Four ways to add someone who was in the meeting but said nothing (Robin,
// 4 Dec 2026: "eine Person spontan zum Meeting dazugeholt … erscheint also
// auch nicht als speaker"). Design exploration, not a regression test: the
// real meeting page with the proposals drawn into it. All people invented.
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/add-person-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/add-person-versions";

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

const MIC_OFF = `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="2" x2="22" y1="2" y2="22"/><path d="M18.89 13.23A7.12 7.12 0 0 0 19 12v-2"/><path d="M5 10v2a7 7 0 0 0 12 5"/><path d="M15 9.34V5a3 3 0 0 0-5.68-1.33"/><path d="M9 9v3a3 3 0 0 0 5.12 2.12"/><line x1="12" x2="12" y1="19" y2="22"/></svg>`;
const PLUS = `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>`;
const CHECK = `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>`;

const chip = (inner: string, extra = "") =>
  `<span class="h-[22px] px-2 inline-flex items-center rounded-md text-[11px] font-medium bg-wash text-ink-2" style="${extra}">${inner}</span>`;
const plusChip = (active = false) =>
  `<span class="h-[22px] px-2 inline-flex items-center gap-1 rounded-md text-[11px] font-medium text-ink-3" style="border:1px dashed var(--color-ink-3, #6b7079);${active ? "box-shadow:0 0 0 1px var(--color-logo-primary,#4c8dff);color:var(--color-text,#ecedef);border-style:solid;border-color:transparent" : ""}">${PLUS}Person</span>`;
const silentChip = (name: string) =>
  `<span title="War dabei, hat nichts gesagt · bekommt die Notizen" class="h-[22px] px-2 inline-flex items-center gap-1.5 rounded-md text-[11px] font-medium text-ink-2" style="border:1px dashed var(--color-ink-3,#6b7079)"><span class="size-1.5 rounded-full bg-emerald-400"></span>${name}<span class="text-ink-3" style="display:inline-flex">${MIC_OFF}</span></span>`;
const kbd = (k: string, onFill = false) =>
  `<kbd class="inline-flex items-center justify-center h-[18px] min-w-[18px] px-1 rounded-[5px] text-[11px] font-medium" style="${onFill ? "background:rgba(255,255,255,.18);color:#fff" : "background:var(--color-wash,#2a2c31);color:var(--color-ink-2,#a4a8b0);border:1px solid var(--color-line,#33363c)"}">${k}</kbd>`;
const field = (value: string, placeholder: string, focus = false) =>
  `<div class="w-full h-8 px-2.5 rounded-md bg-wash border ${focus ? "border-logo-primary" : "border-line"} text-[13px] flex items-center ${value ? "text-text" : "text-ink-3"}">${value || placeholder}${focus ? '<span style="display:inline-block;width:1px;height:15px;background:currentColor;margin-left:1px"></span>' : ""}</div>`;
const row = (initials: string, name: string, sub: string, hl = false) =>
  `<div class="flex items-center gap-2 px-1 py-1 rounded-md ${hl ? "bg-wash" : ""}"><span class="size-6 rounded-full grid place-items-center bg-wash text-[10px] font-semibold text-ink-2 shrink-0">${initials}</span><span class="flex flex-col min-w-0"><span class="text-[13px] font-medium truncate">${name}</span><span class="text-[11px] text-ink-3 truncate">${sub}</span></span></div>`;
const addButton = () =>
  `<div class="flex justify-end"><span class="h-7 ps-3 pe-1.5 inline-flex items-center gap-2 rounded-[8px] text-[13px] font-medium text-white bg-background-ui">Hinzufügen ${kbd("↩", true)}</span></div>`;
const card = (
  inner: string,
  top: number,
  left: number,
  arrow: number,
  w = 300,
) =>
  `<div class="vb-card p-3 flex flex-col gap-2.5 absolute z-20 border border-line-strong shadow-[0_16px_40px_rgba(0,0,0,0.45)]" style="top:${top}px;left:${left}px;width:${w}px"><span class="absolute -top-[6px] size-[10px] rotate-45 bg-[var(--vb-card)] border-l border-t border-line-strong" style="left:${arrow}px"></span>${inner}</div>`;
const note = (html: string) =>
  `<p class="text-[12px] text-ink-2 flex flex-wrap items-center gap-x-1.5">${html}<span class="text-ink-2 underline underline-offset-2">Rückgängig</span></p>`;

const suggestions = [
  row(
    "MS",
    "Mia Sand",
    "eingeladen zu „1:1 mit Jonas“ · mia.sand@example.com",
    true,
  ),
  row("MR", "Mika Roth", "mika.roth@example.org"),
].join("");

async function meetingPage(page: Page) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    emails: {
      "Lea Brandt": ["lea@example.com"],
      "Jonas Weber": ["jonas@example.org"],
    },
    m1: { speakers: ["Du", "Lea Brandt", "Jonas Weber"] },
  });
  await page.getByText("Wochenplanung Produkt").first().click();
  await page
    .getByRole("button", { name: "Jonas Weber", exact: true })
    .waitFor();
}

/** The chip row (the parent of the "Du" chip) and its column. */
async function draw(page: Page, fn: string, arg: unknown) {
  await page.evaluate(
    ([fn, arg]) => {
      const du = [...document.querySelectorAll("button")].find(
        (b) => b.textContent?.trim() === "Du",
      )!;
      const chips = du.parentElement as HTMLElement;
      const box = chips.parentElement as HTMLElement;
      // eslint-disable-next-line no-new-func
      new Function("chips", "box", "a", fn)(chips, box, arg);
    },
    [fn, arg] as const,
  );
  await page.waitForTimeout(250);
}
const shot = (page: Page, name: string) =>
  page.screenshot({ path: `${OUT}/${name}.png` });

test("A chip am Ende", async ({ page }) => {
  await meetingPage(page);
  // The card hangs from "+ Person", like a speaker's card.
  const cardInner = [
    `<span class="text-[13px] text-ink-2">Wer war noch dabei?</span>`,
    field("Mi", "Name eingeben …", true),
    `<div class="flex flex-col -mx-1">${suggestions}</div>`,
    `<p class="text-[11px] text-ink-3">Hat nichts gesagt? Kommt in die Notiz und bekommt sie per Mail.</p>`,
  ].join("");
  await draw(
    page,
    `chips.insertAdjacentHTML("beforeend", a.plus);
     const p = chips.lastElementChild;
     const left = Math.max(0, p.offsetLeft - 10);
     box.insertAdjacentHTML("beforeend", a.card.replace("TOP", p.offsetTop + p.offsetHeight + 8).replace("LEFT", left).replace("ARROW", p.offsetLeft - left + p.offsetWidth/2 - 5));`,
    {
      plus: plusChip(true),
      card: card(cardInner, 0, 0, 0)
        .replace("top:0px;left:0px", "top:TOPpx;left:LEFTpx")
        .replace("left:0px", "left:ARROWpx"),
    },
  );
  await shot(page, "A-karte");
  await page.reload();
  await meetingPage(page);
  await draw(
    page,
    `chips.insertAdjacentHTML("beforeend", a.chips); box.insertAdjacentHTML("beforeend", a.note);`,
    {
      chips: silentChip("Mia Sand") + plusChip(),
      note: note(
        "<span>Mia Sand war dabei, ohne zu sprechen, und bekommt die Notizen.</span>",
      ),
    },
  );
  await shot(page, "A-danach");
});

test("B eigene Zeile Auch dabei", async ({ page }) => {
  await meetingPage(page);
  const label = (t: string) =>
    `<span class="text-[11px] text-ink-3 w-[64px] shrink-0">${t}</span>`;
  const input = `<span class="h-[22px] w-[150px] px-2 inline-flex items-center rounded-md text-[11px] bg-wash text-text" style="box-shadow:0 0 0 1px var(--color-logo-primary,#4c8dff)">Mi<span style="display:inline-block;width:1px;height:12px;background:currentColor;margin-left:1px"></span></span>`;
  const list = `<div class="vb-card p-1.5 flex flex-col absolute z-20 border border-line-strong shadow-[0_16px_40px_rgba(0,0,0,0.45)]" style="width:300px;top:TOPpx;left:LEFTpx">${suggestions}<div class="flex items-center gap-2 px-1 py-1 text-[12px] text-ink-3">„Mi“ neu anlegen ${kbd("↩")}</div></div>`;
  await draw(
    page,
    `chips.insertAdjacentHTML("beforebegin", '<div class="flex items-center gap-1.5">' + a.l1 + '</div>');
     const head = chips.previousElementSibling; head.appendChild(chips);
     head.insertAdjacentHTML("afterend", '<div class="flex items-center gap-1.5">' + a.l2 + a.input + '</div>');
     const r = head.nextElementSibling; const i = r.lastElementChild;
     box.insertAdjacentHTML("beforeend", a.list.replace("TOP", r.offsetTop + r.offsetHeight + 6).replace("LEFT", i.offsetLeft));`,
    { l1: label("Sprechen"), l2: label("Auch dabei"), input, list },
  );
  await shot(page, "B-tippen");
  await page.reload();
  await meetingPage(page);
  await draw(
    page,
    `chips.insertAdjacentHTML("beforebegin", '<div class="flex items-center gap-1.5">' + a.l1 + '</div>');
     const head = chips.previousElementSibling; head.appendChild(chips);
     head.insertAdjacentHTML("afterend", '<div class="flex items-center gap-1.5">' + a.l2 + a.rest + '</div>');`,
    {
      l1: label("Sprechen"),
      l2: label("Auch dabei"),
      rest:
        chip(
          `<span class="size-1.5 rounded-full bg-emerald-400 me-1.5"></span>Mia Sand<span class="ms-1.5 text-ink-3">×</span>`,
        ) +
        `<span class="h-[22px] px-1.5 inline-flex items-center gap-1 text-[11px] text-ink-3">${PLUS}Person</span>`,
    },
  );
  await shot(page, "B-danach");
});

test("C Liste aller dabei", async ({ page }) => {
  await meetingPage(page);
  const person = (name: string, sub: string, on: boolean) =>
    `<div class="flex items-center gap-2 px-1 py-1 rounded-md"><span class="size-4 rounded grid place-items-center ${on ? "bg-background-ui text-white" : "border border-ink-3"}">${on ? CHECK : ""}</span><span class="flex flex-col min-w-0"><span class="text-[13px] font-medium truncate">${name}</span><span class="text-[11px] text-ink-3 truncate">${sub}</span></span></div>`;
  const inner = [
    `<span class="text-[13px] text-ink-2">Dabei waren</span>`,
    `<div class="flex flex-col -mx-1">`,
    person("Du", "spricht", true),
    person("Lea Brandt", "spricht · lea@example.com", true),
    person("Jonas Weber", "spricht · jonas@example.org", true),
    person("Tim Kraus", "eingeladen, hat nichts gesagt", false),
    `</div>`,
    `<div class="border-t border-line pt-2.5 flex flex-col gap-2">`,
    field("Mia S", "Person hinzufügen …", true),
    `<div class="flex flex-col -mx-1">${row("MS", "Mia Sand", "mia.sand@example.com", true)}</div></div>`,
    `<p class="text-[11px] text-ink-3">Wer angehakt ist, steht in der Notiz und bekommt sie per Mail.</p>`,
  ].join("");
  await draw(
    page,
    `const meta = [...document.querySelectorAll("div")].find((d) => d.children.length === 0 && d.textContent.startsWith("Heute, 10:00"));
     meta.insertAdjacentHTML("beforeend", a.link);
     const l = meta.lastElementChild; const col = box.parentElement; col.style.position = "relative";
     const c = col.getBoundingClientRect(), r = l.getBoundingClientRect();
     const left = r.left - c.left - 20;
     col.insertAdjacentHTML("beforeend", a.card.replace("TOP", r.bottom - c.top + 8).replace("LEFT", left).replace("ARROW", r.left - c.left - left + r.width/2 - 5));`,
    {
      link: ` · <span class="text-text underline underline-offset-2" style="text-decoration-style:dotted">3 dabei ▾</span>`,
      card: card(inner, 0, 0, 0)
        .replace("top:0px;left:0px", "top:TOPpx;left:LEFTpx")
        .replace("left:0px", "left:ARROWpx"),
    },
  );
  await shot(page, "C-liste");
});

test("D im Menü, dann Fenster", async ({ page }) => {
  await meetingPage(page);
  const inner = [
    `<div class="text-[15px] font-semibold">Person hinzufügen</div>`,
    `<p class="text-[12px] text-ink-3 -mt-1">Für jemanden, der dabei war, aber nichts gesagt hat. Steht dann in der Notiz und bekommt sie per Mail.</p>`,
    field("Mia Sand", "Name", true),
    field("mia.sand@example.com", "E-Mail-Adresse"),
    `<div class="flex justify-end gap-2"><span class="h-7 px-3 inline-flex items-center rounded-[8px] text-[13px] text-ink-2 bg-wash">Abbrechen</span><span class="h-7 ps-3 pe-1.5 inline-flex items-center gap-2 rounded-[8px] text-[13px] font-medium text-white bg-background-ui">Hinzufügen ${kbd("↩", true)}</span></div>`,
  ].join("");
  await draw(
    page,
    `document.body.insertAdjacentHTML("beforeend", '<div style="position:fixed;inset:0;background:rgba(0,0,0,.45);z-index:50;display:grid;place-items:center"><div class="vb-card flex flex-col gap-3 border border-line-strong shadow-[0_16px_40px_rgba(0,0,0,0.45)]" style="width:380px;padding:20px">' + a + '</div></div>');`,
    inner,
  );
  await shot(page, "D-fenster");
});
