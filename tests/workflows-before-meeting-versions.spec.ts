import { test, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

// "Vor dem Meeting" (Robin picked version A, 3 Dec 2026; B–D and the
// briefing card are dropped, see docs/research/workflows-before-meeting-2026-12.md)
// Before: four versions of "Vor dem Meeting" on the Workflows page (card
// workflows-before-meeting, design exploration, not a regression test):
// the calendar reminder as the first built-in step before a meeting, with
// its lead time, and hooks that run X minutes before a calendar meeting
// with its title, time, people and link. Each shot is the real Workflows
// page (fake app, invented people and meetings) with the new section drawn
// into it from the page's own elements.
// Runs only with DESIGN=1:
//   DESIGN=1 SHOT_DIR=… bunx playwright test tests/workflows-before-meeting-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/workflows-before-meeting";
test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

const de: Scenario = { lang: "de", theme: "dark", section: "workflows" };

const svg = (body: string, s = 15) =>
  `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
// lucide icons
const I = {
  bell: svg(
    `<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M22 8c0-2.3-.8-4.3-2-6"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/><path d="M4 2C2.8 3.7 2 5.7 2 8"/>`,
  ),
  history: svg(
    `<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>`,
  ),
  list: svg(
    `<path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/>`,
  ),
  terminal: svg(
    `<path d="m7 11 2-2-2-2"/><path d="M11 13h4"/><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/>`,
  ),
  cal: svg(
    `<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/>`,
    14,
  ),
  quote: svg(
    `<path d="M16 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z"/><path d="M5 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z"/>`,
    12,
  ),
};

type StepSpec = {
  dot: "on" | "off" | "draft";
  title: string;
  sub: string;
  icon: string;
  tag?: string;
  right?: string;
  hero?: boolean;
  draft?: boolean;
  last?: boolean;
  time?: string;
  id?: string;
};

/** Builds the section in the page: clones the page's own step row, group
 * head and switch so every pixel matches the shipped page. */
async function draw(
  page: Page,
  opts: {
    steps: StepSpec[];
    head: string;
    /** HTML put between the group head and the first step. */
    above?: string;
    /** Move "Beim Start eines Meetings" before "Nach jedem Meeting". */
    reorder?: boolean;
    /** Label "Meeting beginnt" between before and start. */
    startLine?: boolean;
  },
) {
  await page.evaluate(({ steps, head, above, reorder, startLine }) => {
    const tmpl = document.querySelector("[data-workflow='sokki:mail_notes']")!;
    const sw = tmpl.querySelector("label")!;
    const heads = [...document.querySelectorAll("div")].filter(
      (d) =>
        d.className.includes("tracking-[.04em]") &&
        d.className.includes("uppercase"),
    );
    const after = heads.find((h) => h.textContent === "Nach jedem Meeting")!;
    const start = heads.find(
      (h) => h.textContent === "Beim Start eines Meetings",
    )!;
    const parent = after.parentElement!;
    if (reorder) {
      const moving: Element[] = [start];
      let n = start.nextElementSibling;
      while (
        n &&
        !heads.includes(n as HTMLDivElement) &&
        !n.className.includes("mt-8")
      ) {
        moving.push(n);
        n = n.nextElementSibling;
      }
      for (const m of moving) parent.insertBefore(m, after);
      if (startLine) {
        const l = document.createElement("div");
        l.innerHTML = `<div style="display:flex;align-items:center;gap:10px;margin:14px 0 -6px;font-size:11.5px;color:rgba(236,237,239,.55)"><span style="flex:1;height:1px;background:rgba(128,128,128,.28)"></span>Meeting beginnt<span style="flex:1;height:1px;background:rgba(128,128,128,.28)"></span></div>`;
        parent.insertBefore(l.firstElementChild!, start);
      }
    }
    const anchor = reorder ? start : after;
    const h = after.cloneNode(true) as HTMLElement;
    h.textContent = head;
    h.style.marginTop = "18px";
    parent.insertBefore(
      h,
      startLine && reorder ? anchor.previousElementSibling! : anchor,
    );
    const insertAt = h.nextElementSibling!;
    if (above) {
      const d = document.createElement("div");
      d.innerHTML = above;
      parent.insertBefore(d, insertAt);
    }
    for (const s of steps) {
      const el = tmpl.cloneNode(true) as HTMLElement;
      el.dataset.workflow = s.id ?? "x";
      const dot = el.querySelector("span.size-3") as HTMLElement;
      dot.className = dot.className
        .split(" ")
        .filter((c) => !/^(bg-|border-(?!2))/.test(c))
        .join(" ");
      dot.className +=
        s.dot === "on"
          ? " bg-logo-primary border-logo-primary"
          : s.dot === "draft"
            ? " border-dashed border-logo-primary bg-transparent"
            : " border-ink-3 bg-transparent";
      if (s.last) el.querySelector("span.flex-1.w-0\\.5")?.remove();
      if (s.time) {
        const rail = el.firstElementChild as HTMLElement;
        rail.style.position = "relative";
        const t = document.createElement("span");
        t.textContent = s.time;
        t.style.cssText =
          "position:absolute;right:26px;top:14px;font-size:11px;font-weight:600;color:rgba(236,237,239,.55);white-space:nowrap;font-variant-numeric:tabular-nums";
        rail.appendChild(t);
      }
      const card = el.querySelector(".rounded-xl") as HTMLElement;
      if (s.draft) {
        card.className = card.className
          .replace("border-line bg-wash", "")
          .concat(" border-dashed border-logo-primary/70 bg-logo-primary/5");
      } else if (s.hero) {
        card.className = card.className
          .replace("border-line bg-wash", "")
          .concat(" border-logo-primary/45 bg-logo-primary/10");
      }
      (el.querySelector("span.size-7") as HTMLElement).innerHTML = s.icon;
      const title = el.querySelector(".font-semibold.truncate") as HTMLElement;
      title.textContent = s.title;
      if (s.tag) title.insertAdjacentHTML("afterend", s.tag);
      (
        el.querySelector(".text-\\[12px\\].text-ink-3") as HTMLElement
      ).innerHTML = s.sub;
      const right = el.querySelector(".gap-2.shrink-0") as HTMLElement;
      right.innerHTML = s.right ?? "";
      right.querySelectorAll("i[data-switch]").forEach((i) => {
        const c = sw.cloneNode(true) as HTMLElement;
        (c.querySelector("input") as HTMLInputElement).checked =
          i.getAttribute("data-switch") === "on";
        i.replaceWith(c);
      });
      parent.insertBefore(el, insertAt);
    }
  }, opts);
}

const tag = (text: string, blue = false) =>
  `<span class="inline-flex items-center h-[18px] px-1.5 rounded-full text-[11px] shrink-0 ${blue ? "bg-logo-primary/15 text-[#bcd3ff]" : "bg-wash text-ink-2"}">${text}</span>`;
const select = (text: string) =>
  `<span style="height:24px;display:inline-flex;align-items:center;gap:4px;border-radius:6px;padding:0 6px 0 8px;font-size:12px;background:rgba(128,128,128,.14);color:rgba(236,237,239,.9);white-space:nowrap">${text}<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="m6 9 6 6 6-6"/></svg></span>`;
const btn = (text: string, blue = false) =>
  `<span style="height:26px;display:inline-flex;align-items:center;border-radius:7px;padding:0 10px;font-size:12.5px;font-weight:500;white-space:nowrap;${blue ? "background:#3567cc;color:#fff" : "background:rgb(57,58,61);color:#ecedef"}">${text}</span>`;
const ON = `<i data-switch="on"></i>`;

// The made-up next meeting in every version.
const REMINDER: StepSpec = {
  id: "reminder",
  dot: "on",
  icon: I.bell,
  title: "Erinnerung mit Beitreten",
  sub: "vor jedem Kalender-Meeting · ein Klick tritt bei und nimmt auf",
  right: `${select("3 Min. vorher")}${ON}`,
};
const OWN: StepSpec = {
  id: "crm-lookup",
  dot: "on",
  icon: I.terminal,
  title: "crm-notiz",
  tag: tag("eigener Hook"),
  sub: "15 Min. vorher · ./crm-notiz.sh · zuletzt heute 09:45 ✓",
  right: ON,
  last: true,
};

async function shot(page: Page, name: string) {
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${OUT}/${name}.png` });
}

async function openPage(page: Page) {
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, de);
  await page.getByRole("heading", { name: "Workflows" }).waitFor();
}

test("A · Zeitstrahl (Empfehlung)", async ({ page }) => {
  await openPage(page);
  await draw(page, {
    head: "Vor dem Meeting",
    reorder: true,
    startLine: true,
    steps: [
      {
        ...OWN,
        last: false,
        time: "−15 Min.",
        sub: "./crm-notiz.sh · zuletzt heute 09:45 ✓",
      },
      { ...REMINDER, time: "−3 Min.", last: true },
    ],
  });
  await shot(page, "A-zeitstrahl");
});
