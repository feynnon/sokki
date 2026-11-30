import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Spelling variant, likely typo or new word: four versions of the dictionary pill
// and of where repeated typos show (design exploration, not a regression test).
// The real pill (overlay page and its CSS) with its text swapped, and the real
// Vocabulary page with a drawn card, on a drawn Mac screen with the fake app behind.
// Made-up and generic words only.
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/spelling-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/spelling-versions";

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");
test.use({ viewport: { width: 1120, height: 720 } });

type Btn = { text: string; kb?: string; go?: boolean };
type Pill = { label: string; buttons: Btn[]; x?: boolean; check?: boolean };

const ADD = "⌃⌥W";
const EDIT = "⌃⌥E";

/** The real word pill, with its row rebuilt from `p`; returns a PNG of the pill. */
async function pill(page: Page, p: Pill): Promise<Buffer> {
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
  await page.evaluate((p) => {
    const card = document.querySelector<HTMLElement>(
      "[data-testid=word-pill]",
    )!;
    card.style.maxWidth = "none";
    const row = card.querySelector<HTMLElement>(".swordrow")!;
    const check = p.check
      ? `<svg class="wcheck" viewBox="0 0 16 16"><path d="M3.5 8.5 L6.5 11.5 L12.5 4.5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>`
      : "";
    const btns = p.buttons
      .map(
        (b) =>
          `<button class="wbtn${b.go ? " go" : ""}">${b.text}${b.kb ? `<kbd class="wkb">${b.kb}</kbd>` : ""}</button>`,
      )
      .join("");
    const x = p.x
      ? `<button class="sx"><svg viewBox="0 0 16 16"><path d="M4 4 L12 12 M12 4 L4 12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg></button>`
      : "";
    row.innerHTML = `${check}<span class="wlabel">${p.label}</span>${btns}${x}`;
  }, p);
  await page.waitForTimeout(250);
  return page.getByTestId("word-pill").screenshot({ omitBackground: true });
}

/** A small grey tag in front of the pill's text ("British", "Typo?", "New"). */
const tag = (t: string, c = "rgba(255,255,255,.12)") =>
  `<span style="display:inline-block;margin-right:7px;padding:1px 7px;border-radius:8px;background:${c};font-size:10.5px;font-weight:600;letter-spacing:.02em">${t}</span>`;
const b = (w: string) => `<b class="wword">${w}</b>`;

let mainPng: string;

async function sokkiWindow(page: Page) {
  if (mainPng) return mainPng;
  await open(page, { lang: "en", theme: "dark", section: "meetings" });
  await page.waitForTimeout(600);
  mainPng = (await page.screenshot()).toString("base64");
  return mainPng;
}

/** A full Mac screen: Sokki behind, a mail being typed in front, the pill where the
 * dictation pill sits (bottom centre, 15 pt above the screen's edge). */
async function screen(
  page: Page,
  name: string,
  typed: string,
  pillPng: Buffer | null,
) {
  const main = await sokkiWindow(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.setContent(`<!doctype html><html><body style="margin:0;width:1440px;height:900px;overflow:hidden;font-family:-apple-system,system-ui,sans-serif;background:linear-gradient(160deg,#1d2b4a 0%,#3a2f5c 45%,#0f1a2e 100%)">
  <div style="height:26px;background:rgba(20,20,24,.55);backdrop-filter:blur(20px);color:#eee;font-size:13px;display:flex;align-items:center;gap:20px;padding:0 16px"><b>Mail</b><span>File</span><span>Edit</span><span>View</span><span style="margin-left:auto">Mon 30 Nov 19:20</span></div>
  <img src="data:image/png;base64,${main}" style="position:absolute;left:40px;top:60px;width:1120px;height:720px;border-radius:12px;box-shadow:0 20px 60px rgba(0,0,0,.55);filter:brightness(.85)">
  <div style="position:absolute;left:520px;top:150px;width:820px;height:560px;border-radius:12px;background:#1f1f23;box-shadow:0 30px 80px rgba(0,0,0,.6);border:1px solid rgba(255,255,255,.08);color:#e8e8ea;overflow:hidden">
    <div style="height:38px;display:flex;align-items:center;gap:8px;padding:0 14px;border-bottom:1px solid rgba(255,255,255,.07)"><i style="width:12px;height:12px;border-radius:6px;background:#ff5f57"></i><i style="width:12px;height:12px;border-radius:6px;background:#febc2e"></i><i style="width:12px;height:12px;border-radius:6px;background:#28c840"></i><span style="margin-left:14px;font-size:13px;color:#aaa">New Message</span></div>
    <div style="padding:14px 22px;font-size:13px;color:#999;border-bottom:1px solid rgba(255,255,255,.07)">To: Mira Feldbach</div>
    <div style="padding:14px 22px;font-size:13px;color:#999;border-bottom:1px solid rgba(255,255,255,.07)">Subject: Plan for Friday</div>
    <div style="padding:20px 22px;font-size:15px;line-height:1.6">${typed}<span style="display:inline-block;width:1.5px;height:18px;background:#4f8cff;vertical-align:-3px"></span></div>
  </div>
  ${pillPng ? `<img id="pill" src="data:image/png;base64,${pillPng.toString("base64")}" style="position:absolute;bottom:15px;left:50%;transform:translateX(-50%)">` : ""}
  </body></html>`);
  await page.waitForTimeout(150);
  await page.screenshot({ path: `${OUT}/${name}.png` });
}

const squiggle = (w: string) =>
  `<span style="text-decoration:underline wavy #ff453a;text-underline-offset:3px">${w}</span>`;

/** The Vocabulary page with a drawn card under the abbreviations. */
async function vocab(page: Page, name: string, cardHtml: string, extra = "") {
  await page.setViewportSize({ width: 1120, height: 720 });
  await open(page, { lang: "en", theme: "dark", section: "vocabulary" });
  await page.getByText("Abbreviations, written out as you type").waitFor();
  await page.evaluate(
    ({ cardHtml, extra }) => {
      const cards = Array.from(
        document.querySelectorAll<HTMLElement>(".vb-card"),
      );
      const card = cards[1] ?? cards[0];
      const mine = card.cloneNode(false) as HTMLElement;
      mine.innerHTML = cardHtml;
      if (extra === "top") cards[0].after(mine);
      else card.after(mine);
    },
    { cardHtml, extra },
  );
  await page.waitForTimeout(300);
  // grow to the full page so nothing is cut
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

const row = (left: string, right: string) =>
  `<div style="display:flex;align-items:center;gap:12px;padding:9px 0;border-top:1px solid rgba(255,255,255,.06)"><div style="flex:1;font-size:13px">${left}</div>${right}</div>`;
const smallBtn = (t: string, go = false) =>
  `<button style="height:26px;padding:0 11px;border-radius:7px;border:0;font-size:12px;color:${go ? "#fff" : "#ddd"};background:${go ? "#3a6fd8" : "rgba(255,255,255,.08)"}">${t}</button>`;
const muted = (t: string) => `<span style="color:#8f949c">${t}</span>`;
const head = (t: string, sub = "") =>
  `<div style="font-size:13px;color:#aaa;margin-bottom:6px">${t}</div>${sub ? `<div style="font-size:12px;color:#8f949c;margin-bottom:10px">${sub}</div>` : ""}`;
const arrow = (a: string, c: string) =>
  `<span style="text-decoration:line-through;text-decoration-color:rgba(255,80,80,.7);color:#bbb">${a}</span> → <b>${c}</b>`;

const TYPED_VARIANT = `Hi Mira, I'll organize the room and pick the colour for the posters, `;
const TYPED_TYPO = `Hi Mira, I'll ${squiggle("definately")} be there, `;
const TYPED_NEW = `Hi Mira, the ${squiggle("Quorbit")} demo is ready, `;

// ---------- A: every pill says why (recommended)
test("A · Sagt warum", async ({ page }) => {
  await screen(
    page,
    "A-1-variant",
    TYPED_VARIANT,
    await pill(page, {
      label: `${tag("Two spellings")}You write ${b("organise")} and ${b("organize")}. Keep one?`,
      buttons: [
        { text: "organise", kb: ADD, go: true },
        { text: "organize", kb: EDIT },
      ],
      x: true,
    }),
  );
  await screen(
    page,
    "A-2-typo",
    TYPED_TYPO,
    await pill(page, {
      label: `${tag("Typo?", "rgba(255,159,10,.28)")}${b("definately")} – did you mean ${b("definitely")}?`,
      buttons: [
        { text: "Fix from now on", kb: ADD, go: true },
        { text: "Add as typed", kb: EDIT },
      ],
      x: true,
    }),
  );
  await screen(
    page,
    "A-3-new",
    TYPED_NEW,
    await pill(page, {
      label: `${tag("New word", "rgba(79,140,255,.30)")}Add ${b("Quorbit")} to Vocabulary?`,
      buttons: [
        { text: "Add", kb: ADD, go: true },
        { text: "Edit …", kb: EDIT },
      ],
      x: true,
    }),
  );
  await vocab(
    page,
    "A-4-list",
    head(
      "Typos you repeat",
      "Sokki fixes these as you type, like any typo. Backspace right after keeps what you typed.",
    ) +
      row(
        `${arrow("definately", "definitely")} ${muted("· 4× this week")}`,
        smallBtn("Fixed automatically"),
      ) +
      row(
        `${arrow("recieve", "receive")} ${muted("· 3×")}`,
        smallBtn("Fix from now on", true),
      ) +
      row(
        `${arrow("wierd", "weird")} ${muted("· 2×")}`,
        smallBtn("Fix from now on", true),
      ) +
      `<div style="height:14px"></div>` +
      head("Words you write two ways") +
      row(
        `${b("organise")} ${muted("5×")} · ${b("organize")} ${muted("3×")}`,
        smallBtn("organise", true) +
          smallBtn("organize") +
          smallBtn("Both are fine"),
      ) +
      `<div style="font-size:12px;color:#8f949c;margin-top:10px">British and American spellings are never offered as new words.</div>`,
  );
});

// ---------- B: quiet, only new words get a pill; the rest waits on the page
test("B · Nur neue Wörter", async ({ page }) => {
  await screen(page, "B-1-variant", TYPED_VARIANT, null);
  await screen(page, "B-2-typo", TYPED_TYPO, null);
  await screen(
    page,
    "B-3-new",
    TYPED_NEW,
    await pill(page, {
      label: `Add ${b("Quorbit")} to Vocabulary? ${muted("Not in any English or German dictionary")}`,
      buttons: [
        { text: "Add", kb: ADD, go: true },
        { text: "Edit …", kb: EDIT },
      ],
      x: true,
    }),
  );
  await vocab(
    page,
    "B-4-list",
    `<div style="display:flex;align-items:center;gap:8px;margin-bottom:6px"><span style="font-size:13px;color:#ddd;font-weight:600">Your spelling this week</span><span style="font-size:11px;padding:1px 7px;border-radius:8px;background:#3a6fd8;color:#fff">3 new</span></div>` +
      `<div style="font-size:12px;color:#8f949c;margin-bottom:10px">Words you typed wrong more than once, and words you write in two spellings.</div>` +
      row(
        `${arrow("definately", "definitely")} ${muted("· 4×")}`,
        smallBtn("Fix from now on", true) + smallBtn("It's right"),
      ) +
      row(
        `${arrow("recieve", "receive")} ${muted("· 3×")}`,
        smallBtn("Fix from now on", true) + smallBtn("It's right"),
      ) +
      row(
        `${b("organise")} / ${b("organize")} ${muted("· both used")}`,
        smallBtn("organise", true) + smallBtn("organize") + smallBtn("Both"),
      ),
    "top",
  );
});

// ---------- C: pick a spelling standard once; Sokki keeps you consistent
test("C · Eine Schreibweise", async ({ page }) => {
  await screen(
    page,
    "C-1-variant",
    TYPED_VARIANT.replace("organize", "organise"),
    await pill(page, {
      label: `${arrow("organize", "organise")} ${muted("British, as you set")}`,
      buttons: [
        { text: "Undo", kb: "⌫" },
        { text: "Keep both", kb: EDIT },
      ],
      check: true,
    }),
  );
  await screen(
    page,
    "C-2-typo",
    TYPED_TYPO,
    await pill(page, {
      label: `${b("definately")} → ${b("definitely")}? ${muted("3rd time")}`,
      buttons: [
        { text: "Fix from now on", kb: ADD, go: true },
        { text: "Add as typed", kb: EDIT },
      ],
      x: true,
    }),
  );
  await screen(
    page,
    "C-3-new",
    TYPED_NEW,
    await pill(page, {
      label: `Add ${b("Quorbit")} to Vocabulary? ${muted("New word")}`,
      buttons: [
        { text: "Add", kb: ADD, go: true },
        { text: "Edit …", kb: EDIT },
      ],
      x: true,
    }),
  );
  const seg = (o: string[], on: number) =>
    `<div style="display:inline-flex;border-radius:8px;background:rgba(255,255,255,.06);padding:2px">${o
      .map(
        (t, i) =>
          `<span style="padding:4px 12px;border-radius:6px;font-size:12px;${i === on ? "background:#3a6fd8;color:#fff" : "color:#ccc"}">${t}</span>`,
      )
      .join("")}</div>`;
  await vocab(
    page,
    "C-4-list",
    head("English spelling") +
      row(
        `Sokki writes English words the same way every time.`,
        seg(["British", "American", "Both"], 0),
      ) +
      `<div style="height:14px"></div>` +
      head("Typos you repeat") +
      row(
        `${arrow("definately", "definitely")} ${muted("· 4×")}`,
        smallBtn("Fixed automatically"),
      ) +
      row(
        `${arrow("recieve", "receive")} ${muted("· 3×")}`,
        smallBtn("Fix from now on", true),
      ),
    "top",
  );
});

// ---------- D: the pill shows the choices as words; a tally lives in Settings › Typing
test("D · Wörter zur Wahl", async ({ page }) => {
  await screen(
    page,
    "D-1-variant",
    TYPED_VARIANT,
    await pill(page, {
      label: `${b("organize")} ${muted("or")}`,
      buttons: [
        { text: "organise", kb: ADD, go: true },
        { text: "both fine", kb: EDIT },
      ],
      x: true,
    }),
  );
  await screen(
    page,
    "D-2-typo",
    TYPED_TYPO,
    await pill(page, {
      label: `${b("definately")} ${muted("or")}`,
      buttons: [
        { text: "definitely", kb: ADD, go: true },
        { text: "definately", kb: EDIT },
      ],
      x: true,
    }),
  );
  await screen(
    page,
    "D-3-new",
    TYPED_NEW,
    await pill(page, {
      label: `${b("Quorbit")} ${muted("or")}`,
      buttons: [
        { text: "Add Quorbit", kb: ADD, go: true },
        { text: "Edit …", kb: EDIT },
      ],
      x: true,
    }),
  );
  await vocab(
    page,
    "D-4-list",
    head("Typing record", "From your last 7 days. Nothing leaves this Mac.") +
      `<div style="display:flex;gap:14px;margin:6px 0 12px">${[
        ["212", "typos fixed"],
        ["9", "typed wrong twice or more"],
        ["2", "words in two spellings"],
      ]
        .map(
          ([n, t]) =>
            `<div style="flex:1;padding:10px 12px;border-radius:10px;background:rgba(255,255,255,.05)"><div style="font-size:20px;font-weight:650">${n}</div><div style="font-size:12px;color:#8f949c">${t}</div></div>`,
        )
        .join("")}</div>` +
      row(
        `${arrow("definately", "definitely")} ${muted("· 4×")}`,
        smallBtn("Fix from now on", true),
      ) +
      row(`${b("organise")} / ${b("organize")}`, smallBtn("Pick one")),
    "top",
  );
});
