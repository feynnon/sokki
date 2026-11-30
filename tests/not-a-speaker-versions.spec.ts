import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Four looks for "Kein Sprecher" (design exploration, not a regression test).
// Robin, 30 Nov 2026: a "speaker" that is only the call's echo or noise
// should leave the transcript, by hand. Invented people and lines.
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/not-a-speaker-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/not-a-speaker";

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

async function meeting(page: Page) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    emails: {
      "Lea Brandt": ["lea@example.com"],
      "Jonas Weber": ["jonas@example.org"],
    },
    m1: { speakers: ["Du", "Lea Brandt", "Jonas Weber", "Speaker 3"] },
  });
  await page.getByText("Wochenplanung Produkt").first().click();
  await page.waitForTimeout(400);
}

const shot = async (page: Page, name: string) => {
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${OUT}/${name}.png` });
};

test("baseline", async ({ page }) => {
  await meeting(page);
  await shot(page, "0-heute");
  await page.getByRole("button", { name: "Speaker 3", exact: true }).click();
  await shot(page, "0-karte");
});

const KBD = (k: string) =>
  `<kbd class="inline-flex items-center justify-center h-[18px] min-w-[18px] px-1 rounded-[4px] font-sans text-[11px] font-medium leading-none whitespace-nowrap border border-line-strong text-ink-2">${k}</kbd>`;
const ICON = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5 6 9H2v6h4l5 4V5z"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/></svg>`;

const card = (page: Page) =>
  page.getByRole("dialog", { name: "Speaker 3 ist …" });

/** The chip row after Speaker 3 went: chip gone, one line with Rückgängig. */
async function gone(page: Page, text: string) {
  await page.keyboard.press("Escape");
  await page.evaluate((text) => {
    const chip = [...document.querySelectorAll("button")].find(
      (b) => b.textContent?.trim() === "Speaker 3",
    );
    const row = chip?.parentElement;
    chip?.remove();
    const p = document.createElement("p");
    p.className =
      "text-[12px] text-ink-2 flex flex-wrap items-center gap-x-1.5";
    p.innerHTML = `<span>${text}</span><button type="button" class="text-ink-2 underline underline-offset-2 hover:text-text cursor-pointer">Rückgängig</button>`;
    row?.parentElement?.querySelector("p")?.remove();
    row?.after(p);
  }, text);
}

test("1 in der Karte unten", async ({ page }) => {
  await meeting(page);
  await page.getByRole("button", { name: "Speaker 3", exact: true }).click();
  await card(page).evaluate(
    (el, [kbd, icon]) => {
      const hint = el.lastElementChild!;
      const row = document.createElement("div");
      row.className = "flex flex-col gap-1 pt-2 border-t border-line";
      row.innerHTML = `<button type="button" class="flex items-center gap-2 px-1 py-1 rounded-md text-start bg-wash cursor-pointer">
      <span class="size-6 rounded-full grid place-items-center bg-wash text-ink-2 shrink-0">${icon}</span>
      <span class="flex flex-col min-w-0 flex-1"><span class="text-[13px] font-medium">Kein Sprecher</span>
      <span class="text-[11px] text-ink-3">Nur Echo oder Rauschen: Zeilen aus dem Transkript</span></span>${kbd}</button>`;
      hint.before(row);
    },
    [KBD("⌫"), ICON],
  );
  await shot(page, "1-karte");
  await gone(
    page,
    "Speaker 3 ist kein Sprecher: 6 Zeilen aus dem Transkript genommen.",
  );
  await shot(page, "1-danach");
});

test("2 Sokki schlaegt es vor", async ({ page }) => {
  await meeting(page);
  const chip = page.getByRole("button", { name: "Speaker 3", exact: true });
  await chip.evaluate((b) => {
    b.className =
      b.className.replace("bg-wash", "") +
      " border border-dashed border-ink-3 text-ink-2";
    b.innerHTML = "Echo?";
  });
  await shot(page, "2-chip");
  await page.getByRole("button", { name: "Echo?" }).click();
  await page.getByRole("dialog").evaluate(
    (el, [kbd, icon]) => {
      const list = el.querySelector("input")!.nextElementSibling!;
      const row = document.createElement("button");
      row.type = "button";
      row.className =
        "flex items-center gap-2 px-1 py-1 rounded-md text-start bg-wash cursor-pointer";
      row.innerHTML = `<span class="size-6 rounded-full grid place-items-center bg-wash text-amber-400 shrink-0">${icon}</span>
      <span class="flex flex-col min-w-0 flex-1"><span class="text-[13px] font-medium">Kein Sprecher</span>
      <span class="text-[11px] text-ink-3">Klingt wie der Call aus deinen Lautsprechern</span></span>${kbd}`;
      list.prepend(row);
    },
    [KBD("↩"), ICON],
  );
  await shot(page, "2-karte");
  await gone(page, "Echo entfernt: 6 Zeilen aus dem Transkript genommen.");
  await shot(page, "2-danach");
});

test("3 x am Chip", async ({ page }) => {
  await meeting(page);
  const chip = page.getByRole("button", { name: "Speaker 3", exact: true });
  await chip.evaluate((b, kbd) => {
    b.classList.add("ring-1", "ring-logo-primary");
    const x = document.createElement("span");
    x.className =
      "ms-1.5 -me-0.5 size-3.5 grid place-items-center rounded-full bg-background-ui text-white text-[10px] leading-none";
    x.textContent = "×";
    b.append(x);
    const tip = document.createElement("div");
    tip.className =
      "vb-card absolute z-30 px-2 py-1.5 border border-line-strong text-[12px] text-ink-2 flex items-center gap-2 whitespace-nowrap";
    tip.style.top = `${b.offsetTop + b.offsetHeight + 6}px`;
    tip.style.left = `${b.offsetLeft}px`;
    tip.innerHTML = `Kein Sprecher (Echo, Rauschen) ${kbd}`;
    b.parentElement!.parentElement!.append(tip);
  }, KBD("⌫"));
  await shot(page, "3-chip");
  await page.evaluate(() => document.querySelector(".z-30")?.remove());
  await gone(page, "Speaker 3 entfernt: 6 Zeilen aus dem Transkript genommen.");
  await shot(page, "3-danach");
});

test("4 ausblenden statt loeschen", async ({ page }) => {
  await meeting(page);
  await page.getByRole("button", { name: "Speaker 3", exact: true }).click();
  await card(page).evaluate((el) => {
    const hint = el.lastElementChild!;
    const row = document.createElement("label");
    row.className =
      "flex items-center justify-between gap-3 pt-2 border-t border-line";
    row.innerHTML = `<span class="flex flex-col"><span class="text-[13px] font-medium">Ist eine Person</span>
      <span class="text-[11px] text-ink-3">Aus: Zeilen werden ausgeblendet, nicht gelöscht</span></span>
      <span class="w-8 h-[18px] rounded-full bg-logo-primary relative shrink-0"><span class="absolute size-[14px] rounded-full bg-white" style="top:2px;right:2px"></span></span>`;
    hint.before(row);
  });
  await shot(page, "4-karte");
  await page.keyboard.press("Escape");
  await page.evaluate(() => {
    const chip = [...document.querySelectorAll("button")].find(
      (b) => b.textContent?.trim() === "Speaker 3",
    )!;
    chip.innerHTML = `<span class="line-through">Speaker 3</span><span class="ms-1.5 text-ink-3">ausgeblendet</span>`;
    chip.classList.add("opacity-60");
    chip.parentElement?.parentElement?.querySelector("p")?.remove();
  });
  await shot(page, "4-danach");
});
