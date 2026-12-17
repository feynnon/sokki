import { test, type Page } from "@playwright/test";
import { open } from "./fake-app";

// Four ways to say that a change in "Sprecher bearbeiten" was saved (Robin,
// 17 Dec 2026: "whed editing a speaker, an indication that this was
// "saved" would be nice"). Design exploration, not a regression test: the
// real edit view with each proposal drawn into it, once saved and once
// failed. All people invented.
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/speaker-saved-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/speaker-saved-versions";

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

const CHECK = `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>`;
const BANG = `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="M12 7v6M12 17h.01"/></svg>`;
const ok = (text: string) =>
  `<span class="inline-flex items-center gap-1 text-[11px] font-medium text-moss">${CHECK}${text}</span>`;
const bad = (text: string) =>
  `<span class="inline-flex items-center gap-1.5 text-[11px] font-medium text-error">${BANG}${text}<span class="text-text underline underline-offset-2 cursor-pointer">Nochmal</span></span>`;

async function editView(page: Page) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: {
      title: "Kennenlernen Nordlicht",
      source_app: "Meet",
      speakers: ["Alex Muster", "Mara Lind", "Jonas Berg"],
    },
    transcript: [
      "[00:04] Alex Muster: Hallo, schön, dass es klappt. Hörst du mich gut?",
      "[00:07] Jonas Berg: Ja, alles klar, Moment, noch kurz das Headset …",
      "[00:12] Mara Lind: So, jetzt besser. Danke für die Einladung!",
      "[00:16] Alex Muster: Gern. Magst du kurz erzählen, was ihr bei Nordlicht baut?",
      "[00:21] Mara Lind: Klar. Wir sind zwölf Leute in Hamburg und machen Planungssoftware für Solarbetriebe.",
    ].join("\n"),
    emails: { "Mara Lind": ["mara@example.org"] },
    naming: {
      m1: {
        "Mara Lind": { named_by: "user", meetings: 4, speech_s: 660 },
        "Alex Muster": { named_by: "user", speech_s: 300 },
      },
    },
  });
  await page.getByText("Kennenlernen Nordlicht").first().click();
  await page.getByRole("tab", { name: "Transkript" }).click();
  await page.getByRole("button", { name: "Mara Lind", exact: true }).click();
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  const card = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
  await card.getByRole("button", { name: "Weitere E-Mail-Adresse" }).click();
  await card
    .getByRole("textbox", { name: "E-Mail-Adresse 2" })
    .fill("mara@nordlicht.example");
  await page.evaluate(() => (document.activeElement as HTMLElement)?.blur());
}

/** Runs `fn` with the card, its email label, the second email row, the
 * head's sub line and the back button. */
async function draw(page: Page, fn: string, arg: unknown) {
  await page.evaluate(
    ([fn, arg]) => {
      const card = document.querySelector(
        '[role="dialog"][aria-label="Sprecher bearbeiten"]',
      ) as HTMLElement;
      const label = [...card.querySelectorAll("span")].find(
        (s) => s.textContent === "E-Mail-Adressen",
      )!;
      const row = (
        card.querySelector(
          'input[aria-label="E-Mail-Adresse 2"]',
        ) as HTMLInputElement
      ).parentElement!;
      const back = card.querySelector(
        'button[aria-label="Zurück"]',
      ) as HTMLElement;
      const sub = back.nextElementSibling!.lastElementChild as HTMLElement;
      // eslint-disable-next-line no-new-func
      new Function("card", "label", "row", "sub", "back", "a", fn)(
        card,
        label,
        row,
        sub,
        back,
        arg,
      );
    },
    [fn, arg] as const,
  );
  await page.waitForTimeout(250);
}
const shot = (page: Page, name: string) =>
  page.screenshot({ path: `${OUT}/${name}.png` });

test("A am Feld", async ({ page }) => {
  await editView(page);
  const at = `label.classList.add("flex","items-center","justify-between"); label.insertAdjacentHTML("beforeend", a);`;
  await draw(page, at, ok("Gespeichert"));
  await shot(page, "A-gespeichert");
  await editView(page);
  await draw(page, at, bad("Nicht gespeichert ·"));
  await shot(page, "A-fehler");
});

test("B im Kopf", async ({ page }) => {
  await editView(page);
  await draw(
    page,
    `sub.classList.remove("truncate"); sub.innerHTML = "Mara Lind · " + a;`,
    ok("gespeichert"),
  );
  await shot(page, "B-gespeichert");
  await editView(page);
  await draw(
    page,
    `sub.classList.remove("truncate"); sub.innerHTML = a;`,
    bad("Nicht gespeichert ·"),
  );
  await shot(page, "B-fehler");
});

test("C das Feld selbst", async ({ page }) => {
  await editView(page);
  const field = (cls: string, icon: string) =>
    `const i = row.querySelector("input"); i.style.borderColor = "var(--color-${cls})"; i.style.background = "var(--color-${cls === "moss" ? "moss-wash" : "error-wash"})";
     row.querySelector("button").outerHTML = '<span class="absolute text-${cls}" style="right:10px">${icon}</span>';`;
  await draw(page, field("moss", CHECK), null);
  await shot(page, "C-gespeichert");
  await editView(page);
  await draw(
    page,
    field("error", BANG) +
      `row.insertAdjacentHTML("afterend", '<div class="ps-0.5">' + a + '</div>');`,
    bad("Nicht gespeichert ·"),
  );
  await shot(page, "C-fehler");
});

test("D am Zurück-Knopf", async ({ page }) => {
  await editView(page);
  await draw(
    page,
    `back.classList.remove("text-ink-2"); back.classList.add("text-moss"); back.style.background = "var(--color-moss-wash)"; back.innerHTML = a;`,
    CHECK.replace(/11/g, "13"),
  );
  await shot(page, "D-gespeichert");
  await editView(page);
  await draw(
    page,
    `back.classList.remove("text-ink-2"); back.classList.add("text-error"); back.style.background = "var(--color-error-wash)"; back.innerHTML = a.icon;
     back.parentElement.insertAdjacentHTML("afterend", '<div class="-mt-1">' + a.line + '</div>');`,
    { icon: BANG.replace(/11/g, "13"), line: bad("Nicht gespeichert ·") },
  );
  await shot(page, "D-fehler");
});
