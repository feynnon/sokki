import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Four ways to keep the notes mail from going to someone Sokki only guessed
// by voice (incident 16 Dec 2026: a guest's voice matched a known person who
// wasn't invited, and the notes went to that person). Design exploration,
// not a regression test: the real meeting page with the proposal drawn into
// it. All people invented.
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/notes-mail-safety-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/notes-mail-safety-versions";

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

const preview = {
  event: "Angebot Q1",
  to: [
    { name: "Lea Brandt", email: "lea@example.com" },
    { name: "Jonas Weber", email: "jonas@example.org" },
  ],
  skipped: [{ who: "Du", why: "me" }],
  subject: "Notizen",
  body: "",
  problem: null,
  mailed: null,
  sending: false,
  in_person: false,
};

const ICON = {
  clock: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="text-ink-3 shrink-0" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/></svg>`,
  pause: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" class="shrink-0" style="color:#f5b14c" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="M10 9v6M14 9v6"/></svg>`,
  shield: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="shrink-0" style="color:#f5b14c" aria-hidden="true"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="M12 8v4M12 16h.01"/></svg>`,
  cal: `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><rect x="3" y="4" width="18" height="18" rx="2"/><path d="M16 2v4M8 2v4M3 10h18"/></svg>`,
  wave: `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M2 12h2M6 8v8M10 5v14M14 9v6M18 7v10M22 12h0"/></svg>`,
  check: `<svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>`,
};
const link = (t: string) =>
  `<span class="text-ink-2 underline underline-offset-2">${t}</span>`;
const dot = `<span class="text-ink-3">·</span>`;
const line = (html: string, extra = "") =>
  `<p class="flex flex-wrap items-center gap-x-1.5 text-[12px] text-ink-2" style="${extra}">${html}</p>`;
const tag = (t: string) =>
  `<span class="h-[16px] px-1.5 inline-flex items-center rounded text-[10px] font-medium" style="background:rgba(245,177,76,.14);color:#f5b14c">${t}</span>`;

async function meetingPage(page: Page) {
  const at = new Date(Date.now() + 12 * 60e3);
  at.setHours(14, 47, 0, 0);
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    emails: {
      "Lea Brandt": ["lea@example.com"],
      "Jonas Weber": ["jonas@example.org"],
    },
    m1: {
      title: "Angebot Q1",
      source_app: "Google Meet",
      speakers: ["Du", "Lea Brandt", "Jonas Weber"],
      mail_at: at.toISOString(),
    },
    extra: { meeting_mail_preview: preview, meeting_mail_hold: null },
  });
  await page
    .getByRole("button", { name: /^Angebot Q1/ })
    .first()
    .click();
  await expect(page.locator("[data-mail-waiting]").first()).toBeVisible();
  // Jonas was named by voice only: the dotted chip of design B (thread
  // e7e997c8, "geratene Namen sind gepunktet").
  await page.evaluate(() => {
    const j = [...document.querySelectorAll("button")].find(
      (b) => b.textContent?.trim() === "Jonas Weber",
    ) as HTMLElement;
    j.style.outline = "1px dashed var(--color-ink-3, #6b7079)";
    j.style.outlineOffset = "-1px";
  });
}

/** Replace the waiting line with `html` (one or more lines). */
async function draw(page: Page, html: string, card = "") {
  await page.evaluate(
    ([html, card]) => {
      const p = document.querySelector("[data-mail-waiting]") as HTMLElement;
      const wrap = document.createElement("div");
      wrap.className = "flex flex-col gap-1.5";
      wrap.innerHTML = html;
      p.replaceWith(wrap);
      if (card) wrap.insertAdjacentHTML("afterend", card);
    },
    [html, card] as const,
  );
  await page.waitForTimeout(250);
}
const shot = (page: Page, name: string) =>
  page.screenshot({ path: `${OUT}/${name}.png` });

test("heute", async ({ page }) => {
  await meetingPage(page);
  await shot(page, "0-heute");
});

test("A Vermutung bleibt draussen", async ({ page }) => {
  await meetingPage(page);
  await draw(
    page,
    line(
      `${ICON.clock}<span>Notizen gehen um 14:47 an Lea Brandt</span>${tag("zum ersten Mal")}${dot}${link("Jetzt senden")}${dot}${link("Nicht senden")}`,
    ) +
      line(
        `${ICON.shield}<span>Ohne Jonas Weber: nur die Stimme passt, nicht eingeladen</span>${dot}${link("Doch an Jonas")}`,
      ),
  );
  await shot(page, "A-vermutung-draussen");
});

test("A ohne Gaesteliste", async ({ page }) => {
  await meetingPage(page);
  await page.evaluate(() => {
    const meta = [...document.querySelectorAll("div,p")].find(
      (d) => d.children.length === 0 && /Google Meet/.test(d.textContent ?? ""),
    );
    if (meta)
      meta.textContent = (meta.textContent ?? "").replace(
        "Google Meet",
        "Vor Ort",
      );
  });
  await page.evaluate(() => {
    const l = [...document.querySelectorAll("button")].find(
      (b) => b.textContent?.trim() === "Lea Brandt",
    ) as HTMLElement;
    l.style.outline = "1px dashed var(--color-ink-3, #6b7079)";
    l.style.outlineOffset = "-1px";
  });
  await draw(
    page,
    line(
      `${ICON.shield}<span>Keine Mail von selbst: beide nur an der Stimme erkannt</span>${dot}${link("Stimmt, an beide senden")}`,
    ),
  );
  await shot(page, "A-ohne-gaesteliste");
});

test("B ganze Mail wartet", async ({ page }) => {
  await meetingPage(page);
  await draw(
    page,
    line(
      `${ICON.pause}<span>Notizen warten: Jonas Weber nur an der Stimme erkannt, nicht eingeladen</span>`,
    ) +
      line(
        `<span class="w-[13px]"></span>${link("Stimmt, an beide senden")}${dot}${link("Nur an Lea Brandt")}${dot}${link("Nicht senden")}`,
      ),
  );
  await shot(page, "B-mail-wartet");
});

test("C Empfaenger abhaken", async ({ page }) => {
  await meetingPage(page);
  const box = (on: boolean) =>
    `<span class="size-[14px] rounded-[4px] grid place-items-center ${on ? "bg-background-ui text-white" : ""}" style="${on ? "" : "border:1px solid var(--color-ink-3,#6b7079)"}">${on ? ICON.check : ""}</span>`;
  const person = (on: boolean, name: string, icon: string, why: string) =>
    `<span class="h-[24px] ps-1.5 pe-2 inline-flex items-center gap-1.5 rounded-md text-[11px] bg-wash ${on ? "text-text" : "text-ink-3"}">${box(on)}<span class="font-medium">${name}</span><span class="inline-flex items-center gap-1 text-ink-3">${icon}${why}</span></span>`;
  await draw(
    page,
    line(
      `${ICON.clock}<span>Notizen gehen um 14:47 an die Angehakten</span>${dot}${link("Jetzt senden")}${dot}${link("Nicht senden")}`,
    ) +
      line(
        `<span class="w-[13px]"></span>${person(true, "Lea Brandt", ICON.cal, "eingeladen · neu")}${person(false, "Jonas Weber", ICON.wave, "nur Stimme")}`,
        "gap:6px",
      ),
  );
  await shot(page, "C-abhaken");
});

test("D Warnkarte", async ({ page }) => {
  await meetingPage(page);
  const card = `<div class="rounded-[10px] p-3 flex flex-col gap-2 max-w-[560px]" style="background:rgba(245,177,76,.08);border:1px solid rgba(245,177,76,.35)">
    <div class="flex items-center gap-2 text-[13px] font-semibold text-text">${ICON.shield}Bevor die Notizen rausgehen</div>
    <p class="text-[12px] text-ink-2 leading-relaxed">Jonas Weber war nicht eingeladen. Sokki hat ihn nur an der Stimme erkannt, nicht sicher. Er bekommt die Notizen erst, wenn du es bestätigst.</p>
    <div class="flex gap-2">
      <span class="h-7 px-3 inline-flex items-center rounded-[8px] text-[12px] font-medium text-white bg-background-ui">Ist Jonas, mitschicken</span>
      <span class="h-7 px-3 inline-flex items-center rounded-[8px] text-[12px] font-medium bg-wash text-ink-2">War jemand anderes …</span>
    </div></div>`;
  await draw(
    page,
    line(
      `${ICON.clock}<span>Notizen gehen um 14:47 an Lea Brandt</span>${dot}${link("Jetzt senden")}${dot}${link("Nicht senden")}`,
    ),
    card,
  );
  await shot(page, "D-warnkarte");
});
