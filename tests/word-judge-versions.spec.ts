import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// The word judge (Robin, 30.11.2026: "don't do anything live … the user needn't decide
// anything there"): Sokki no longer asks about an unknown word on a pill; a language model
// judges it in the background and Sokki keeps the answer as a rule. Four versions of what
// the user sees afterwards (design exploration, not a regression test): the real Vocabulary
// page with a drawn card, and for B a quiet pill on a drawn Mac screen with the fake app
// behind. Made-up words only.
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/word-judge-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/word-judge-versions";

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");
test.use({ viewport: { width: 1120, height: 720 } });

const arrow = (a: string, c: string) =>
  `<span style="text-decoration:line-through;text-decoration-color:rgba(255,80,80,.7);color:#bbb">${a}</span> → <b>${c}</b>`;
const muted = (t: string) => `<span style="color:#8f949c">${t}</span>`;
const head = (t: string, sub = "") =>
  `<div style="font-size:13px;color:#aaa;margin-bottom:6px">${t}</div>${sub ? `<div style="font-size:12px;color:#8f949c;margin-bottom:10px">${sub}</div>` : ""}`;
const row = (left: string, right: string) =>
  `<div style="display:flex;align-items:center;gap:12px;padding:9px 0;border-top:1px solid rgba(255,255,255,.06)"><div style="flex:1;font-size:13px">${left}</div>${right}</div>`;
const smallBtn = (t: string, go = false) =>
  `<button style="height:26px;padding:0 11px;border-radius:7px;border:0;font-size:12px;color:${go ? "#fff" : "#ddd"};background:${go ? "#3a6fd8" : "rgba(255,255,255,.08)"}">${t}</button>`;
const tag = (t: string, c = "rgba(255,255,255,.12)") =>
  `<span style="display:inline-block;margin-left:8px;padding:1px 7px;border-radius:8px;background:${c};font-size:10.5px;font-weight:600;letter-spacing:.02em;color:#ddd">${t}</span>`;
const TYPO = (t = "Typo") => tag(t, "rgba(255,159,10,.28)");
const NEW = () => tag("New word", "rgba(79,140,255,.30)");
const x = `<button style="width:20px;height:20px;border:0;border-radius:10px;background:transparent;color:#8f949c;font-size:13px">✕</button>`;

/** The Vocabulary page with a drawn card (after the word list, or `top`: first). */
async function vocab(
  page: Page,
  name: string,
  cardHtml: string,
  where: "top" | "after-words" | "replace-learned" = "after-words",
  sidebarBadge = "",
) {
  await page.setViewportSize({ width: 1120, height: 720 });
  await open(page, { lang: "en", theme: "dark", section: "vocabulary" });
  await page.getByText("Abbreviations, written out as you type").waitFor();
  await page.evaluate(
    ({ cardHtml, where, sidebarBadge }) => {
      const cards = Array.from(
        document.querySelectorAll<HTMLElement>(".vb-card"),
      );
      if (cardHtml) {
        const mine = cards[0].cloneNode(false) as HTMLElement;
        mine.innerHTML = cardHtml;
        if (where === "top") cards[0].before(mine);
        else cards[0].after(mine);
      }
      if (sidebarBadge) {
        const link = Array.from(
          document.querySelectorAll<HTMLElement>("nav *, aside *"),
        ).find(
          (e) =>
            e.childElementCount === 0 &&
            /^Vocabulary$/.test(e.textContent ?? ""),
        );
        if (link)
          link.insertAdjacentHTML(
            "afterend",
            `<span style="margin-left:6px;padding:0 6px;border-radius:8px;background:#3a6fd8;color:#fff;font-size:10.5px;font-weight:600">${sidebarBadge}</span>`,
          );
      }
    },
    { cardHtml, where, sidebarBadge },
  );
  await page.waitForTimeout(300);
  const h = await page.evaluate(() => {
    let more = 0;
    for (const el of Array.from(document.querySelectorAll<HTMLElement>("*"))) {
      const s = getComputedStyle(el);
      if (/(auto|scroll)/.test(s.overflowY))
        more = Math.max(more, el.scrollHeight - el.clientHeight);
    }
    return more;
  });
  if (h > 0)
    await page.setViewportSize({
      width: 1120,
      height: Math.min(720 + h, 1400),
    });
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${OUT}/${name}.png` });
}

/** A Vocabulary chip as the page draws them, with a small "learned" dot. */
const chip = (w: string, learned = false) =>
  `<span style="display:inline-flex;align-items:center;gap:6px;height:28px;padding:0 6px 0 12px;border-radius:14px;background:rgba(255,255,255,.05);border:1px solid ${learned ? "rgba(79,140,255,.7)" : "rgba(255,255,255,.12)"};font-size:13px;margin:0 8px 8px 0">${learned ? `<span style="width:6px;height:6px;border-radius:3px;background:#4f8cff"></span>` : ""}${w}${x}</span>`;

let mainPng: string;
async function sokkiWindow(page: Page) {
  if (mainPng) return mainPng;
  await open(page, { lang: "en", theme: "dark", section: "meetings" });
  await page.waitForTimeout(600);
  mainPng = (await page.screenshot()).toString("base64");
  return mainPng;
}

/** The real word pill with its row rebuilt; a PNG of it. */
async function pill(page: Page, label: string, buttons: string[]) {
  await open(page, {
    lang: "en",
    theme: "dark",
    path: "/src/overlay/index.html",
  });
  await page.setViewportSize({ width: 900, height: 50 });
  await page.evaluate(() => {
    (window as any).__emit("overlay-word", { kind: "offer", word: "x" });
    (window as any).__emit("show-overlay", "word");
  });
  await page.getByTestId("word-pill").waitFor();
  await page.evaluate(
    ({ label, buttons }) => {
      const card = document.querySelector<HTMLElement>(
        "[data-testid=word-pill]",
      )!;
      card.style.maxWidth = "none";
      const row = card.querySelector<HTMLElement>(".swordrow")!;
      const check = `<svg class="wcheck" viewBox="0 0 16 16"><path d="M3.5 8.5 L6.5 11.5 L12.5 4.5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
      row.innerHTML = `${check}<span class="wlabel">${label}</span>${buttons.map((b) => `<button class="wbtn">${b}</button>`).join("")}`;
    },
    { label, buttons },
  );
  await page.waitForTimeout(250);
  return page.getByTestId("word-pill").screenshot({ omitBackground: true });
}

/** A full Mac screen: Sokki behind, a mail being typed in front, the pill (if any) where the
 * dictation pill sits. */
async function screen(
  page: Page,
  name: string,
  typed: string,
  pillPng: Buffer | null,
) {
  const main = await sokkiWindow(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.setContent(`<!doctype html><html><body style="margin:0;width:1440px;height:900px;overflow:hidden;font-family:-apple-system,system-ui,sans-serif;background:linear-gradient(160deg,#1d2b4a 0%,#3a2f5c 45%,#0f1a2e 100%)">
  <div style="height:26px;background:rgba(20,20,24,.55);color:#eee;font-size:13px;display:flex;align-items:center;gap:20px;padding:0 16px"><b>Mail</b><span>File</span><span>Edit</span><span>View</span><span style="margin-left:auto">Mon 30 Nov 19:20</span></div>
  <img src="data:image/png;base64,${main}" style="position:absolute;left:40px;top:60px;width:1120px;height:720px;border-radius:12px;box-shadow:0 20px 60px rgba(0,0,0,.55);filter:brightness(.85)">
  <div style="position:absolute;left:520px;top:150px;width:820px;height:560px;border-radius:12px;background:#1f1f23;box-shadow:0 30px 80px rgba(0,0,0,.6);border:1px solid rgba(255,255,255,.08);color:#e8e8ea;overflow:hidden">
    <div style="height:38px;display:flex;align-items:center;gap:8px;padding:0 14px;border-bottom:1px solid rgba(255,255,255,.07)"><i style="width:12px;height:12px;border-radius:6px;background:#ff5f57"></i><i style="width:12px;height:12px;border-radius:6px;background:#febc2e"></i><i style="width:12px;height:12px;border-radius:6px;background:#28c840"></i><span style="margin-left:14px;font-size:13px;color:#aaa">New Message</span></div>
    <div style="padding:14px 22px;font-size:13px;color:#999;border-bottom:1px solid rgba(255,255,255,.07)">To: Mira Feldbach</div>
    <div style="padding:14px 22px;font-size:13px;color:#999;border-bottom:1px solid rgba(255,255,255,.07)">Subject: Plan for Friday</div>
    <div style="padding:20px 22px;font-size:15px;line-height:1.6">${typed}<span style="display:inline-block;width:1.5px;height:18px;background:#4f8cff;vertical-align:-3px"></span></div>
  </div>
  ${pillPng ? `<img src="data:image/png;base64,${pillPng.toString("base64")}" style="position:absolute;bottom:15px;left:50%;transform:translateX(-50%)">` : ""}
  </body></html>`);
  await page.waitForTimeout(150);
  await page.screenshot({ path: `${OUT}/${name}.png` });
}

const squiggle = (w: string) =>
  `<span style="text-decoration:underline wavy #ff453a;text-underline-offset:3px">${w}</span>`;
const TYPED = `Hi Mira, the ${squiggle("Quorbit")} demo is ready, I'll ${squiggle("definately")} send it ${squiggle("tomorow")}. `;

// The same made-up list in every version.
const LEARNED: [string, string, "typo" | "new", string][] = [
  ["definately", "definitely", "typo", "2 min ago"],
  ["tomorow", "tomorrow", "typo", "2 min ago"],
  ["Quorbit", "Quorbit", "new", "2 min ago"],
  ["zelvanisch", "Zelvanisch", "new", "yesterday"],
  ["Abstimmugn", "Abstimmung", "typo", "yesterday"],
];
const what = (l: (typeof LEARNED)[number]) =>
  l[2] === "typo" ? `${arrow(l[0], l[1])}${TYPO()}` : `<b>${l[1]}</b>${NEW()}`;

test("A · a list 'Learned while you typed' on the Vocabulary page", async ({
  page,
}) => {
  await screen(page, "A-1-typing", TYPED, null);
  await vocab(
    page,
    "A-2-list",
    head(
      "Learned while you typed",
      "Sokki checks words it doesn't know with your language model (Gemma, on this Mac) when you pause, and keeps the answer: a typo is fixed from now on, a new word is never changed. Undo takes it back.",
    ) +
      LEARNED.map((l) =>
        row(`${what(l)} ${muted("· " + l[3])}`, smallBtn("Undo")),
      ).join(""),
    "after-words",
  );
});

test("B · a quiet pill after each check, and the list", async ({ page }) => {
  await screen(
    page,
    "B-1-pill",
    TYPED + "Talk soon",
    await pill(page, `Sokki learned 2 typos and 1 word`, ["Show", "Undo"]),
  );
  await vocab(
    page,
    "B-2-list",
    head("Learned while you typed") +
      LEARNED.map((l) =>
        row(`${what(l)} ${muted("· " + l[3])}`, smallBtn("Undo")),
      ).join(""),
    "top",
  );
});

test("C · a weekly look back, with a badge", async ({ page }) => {
  await screen(page, "C-1-typing", TYPED, null);
  await vocab(
    page,
    "C-2-week",
    head(
      "This week Sokki learned 3 typo fixes and 2 words",
      "Everything is in use already. Look through it when you like.",
    ) +
      `<div style="display:flex;gap:10px;margin:6px 0 4px">${smallBtn("Looks right", true)}${smallBtn("Show all 5")}</div>` +
      LEARNED.slice(0, 3)
        .map((l) => row(`${what(l)}`, x))
        .join(""),
    "top",
    "5",
  );
});

test("D · in the lists it changes, no log", async ({ page }) => {
  await screen(page, "D-1-typing", TYPED, null);
  await vocab(
    page,
    "D-2-lists",
    head(
      "Words Sokki learned",
      "A blue dot: learned while you typed. ✕ takes a word out.",
    ) +
      `<div style="display:flex;flex-wrap:wrap;margin-top:4px">${chip("Quorbit", true)}${chip("Zelvanisch", true)}${chip("Mendtz")}${chip("Kelvaro")}</div>` +
      `<div style="height:12px"></div>` +
      head(
        "Typos Sokki fixes",
        "Learned while you typed, or set by you. ✕ stops fixing one.",
      ) +
      LEARNED.filter((l) => l[2] === "typo")
        .map((l) =>
          row(`${arrow(l[0], l[1])} ${muted("· learned " + l[3])}`, x),
        )
        .join(""),
    "after-words",
  );
});
