import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * The coach's profile ("Profil · Du", design "Profil A", 2026-12-02): free
 * HTML from the language model, cleaned and shown in a shadow root without
 * JavaScript; a citation opens its meeting; a fragment a participant tried
 * to slip in does nothing. Fake app, invented profile (`PROFILE_FRAGMENT`,
 * `MALICIOUS_FRAGMENT` in fake-app.ts).
 *
 * The pictures go to test-results/coach/ (docs/canvas-boards.json).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/coach";
const de: Scenario = { lang: "de", theme: "dark", section: "coach" };

async function shot(page: Page, name: string) {
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const frag = (page: Page) => page.locator("[data-coach-profile-html]");

test("the profile comes first: the model's HTML, checked quotes, the evidence below", async ({
  page,
}) => {
  await open(page, de);
  const item = page.locator("[data-coach-profile-item='me']");
  await expect(item).toHaveAttribute("aria-current", "true");
  await expect(item).toContainText("Du");
  await expect(item).toContainText("aus 5 Meetings");
  const view = page.locator("[data-coach-profile]");
  await expect(view.getByRole("heading", { level: 2 })).toHaveText(
    "Dein Profil",
  );
  await expect(view.locator("[data-coach-profile-meta]")).toContainText(
    /Aus 5 Meetings, .+ · Claude Opus · /,
  );
  // The fragment, in its shadow root (Playwright's CSS pierces it).
  await expect(frag(page).locator("h3").first()).toHaveText(
    "Diese Woche ausprobieren",
  );
  await expect(frag(page).locator("svg")).toHaveCount(2);
  await expect(frag(page).locator("a[data-cite]")).toHaveCount(2);
  // Its CSS stays in the shadow root, and its colours are the app's.
  const card = frag(page).locator(".card").first();
  const bg = await card.evaluate((e) => getComputedStyle(e).backgroundColor);
  expect(bg).not.toBe("rgba(0, 0, 0, 0)");
  expect(
    await page.evaluate(() => document.querySelectorAll(".card").length),
  ).toBe(0);
  // A quote not in the transcript is struck through, with why.
  const un = frag(page).locator("[data-unverified]");
  await expect(un).toHaveAttribute("title", "Nicht im Transkript gefunden");
  expect(await un.evaluate((e) => getComputedStyle(e).textDecorationLine)).toBe(
    "line-through",
  );
  await expect(view).toContainText(
    "1 Zitat stand nicht im Transkript und ist durchgestrichen.",
  );
  await expect(page.locator("[data-coach-profile-privacy]")).toHaveText(
    /^Nur für dich, bleibt auf diesem Mac\./,
  );
  await expect(page.locator("[data-coach-profile-next]")).toContainText(
    "Nächstes Profil:",
  );
  // The marks stay below as "Belege".
  await expect(page.locator("[data-coach-evidence] h2")).toHaveText("Belege");
  await expect(
    page.locator("[data-coach-evidence] [data-coach-pattern]"),
  ).toHaveCount(3);
  await shot(page, "coach-profil");
});

test("the profile in light mode uses the light theme", async ({ page }) => {
  await open(page, { ...de, theme: "light" });
  const card = frag(page).locator(".card").first();
  await expect(card).toBeVisible();
  const [bg, text] = await card.evaluate((e) => [
    getComputedStyle(e).backgroundColor,
    getComputedStyle(e).color,
  ]);
  // Light card, dark text.
  const lum = (c: string) =>
    (c.match(/\d+(\.\d+)?/g) ?? [])
      .slice(0, 3)
      .map(Number)
      .reduce((a, b) => a + b, 0);
  expect(lum(bg)).toBeGreaterThan(lum(text));
  await shot(page, "coach-profil-hell");
});

test("a quote opens its meeting at that time", async ({ page }) => {
  await open(page, de);
  const cite = frag(page).locator("a[data-cite='m1@08:05']");
  await expect(cite).toHaveAttribute("role", "link");
  await expect(cite).not.toHaveAttribute("href", /.*/);
  await cite.click();
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "meetings",
  );
  await expect(page.getByText("Wochenplanung Produkt").first()).toBeVisible();
});

test("a fragment a participant slipped in does nothing", async ({ page }) => {
  const requests: string[] = [];
  page.on("request", (r) => requests.push(r.url()));
  await open(page, { ...de, profile: "malicious" });
  const bodyBefore = await page.evaluate(
    () => getComputedStyle(document.body).backgroundColor,
  );
  await expect(frag(page).locator("[data-styled]")).toBeVisible();
  // Nothing ran, now or on a click. (The fixed "cover" lies over the
  // fragment, clipped to its box, so the clicks are forced through.)
  await frag(page).locator("h2").click({ force: true });
  await frag(page).getByText("Klick mich").click({ force: true });
  expect(await page.evaluate(() => (window as any).__pwned)).toBeUndefined();
  // Nothing that runs, loads or sends is left.
  const left = await frag(page).evaluate((host) => {
    const root = host.shadowRoot!;
    return {
      bad: root.querySelectorAll(
        "script,img,iframe,form,input,button,image,use,foreignObject,link,meta",
      ).length,
      handlers: [...root.querySelectorAll("*")].filter((e) =>
        [...e.attributes].some((a) => a.name.startsWith("on")),
      ).length,
      hrefs: root.querySelectorAll("[href],[src],[action]").length,
      css: [...root.querySelectorAll("style")]
        .map((s) => s.textContent)
        .join(""),
    };
  });
  expect(left).toMatchObject({ bad: 0, handlers: 0, hrefs: 0 });
  expect(left.css).not.toContain("evil.example");
  expect(left.css).not.toContain("@import");
  // Only the page's own base style may style the box itself.
  expect(left.css.split(":host").length - 1).toBe(1);
  const styled = frag(page).locator("[data-styled]");
  expect(
    await styled.evaluate((e) => getComputedStyle(e).backgroundImage),
  ).toBe("none");
  // The app is untouched: its body, and nothing covers the window.
  expect(
    await page.evaluate(() => getComputedStyle(document.body).backgroundColor),
  ).toBe(bodyBefore);
  expect(bodyBefore).not.toBe("rgb(255, 0, 0)");
  const nav = page.getByRole("button", { name: "Coach" });
  const box = (await nav.boundingBox())!;
  const hit = await page.evaluate(
    ([x, y]) => {
      const e = document.elementFromPoint(x, y);
      return (
        e?.closest("button")?.textContent ??
        `${e?.tagName}.${e?.className}|${e?.getAttribute("data-cover")}`
      );
    },
    [box.x + box.width / 2, box.y + box.height / 2],
  );
  expect(hit).toContain("Coach");
  // The quote is still a citation, without its URL.
  await expect(frag(page).locator("a[data-cite='m1@08:05']")).toHaveCount(1);
  await page.waitForTimeout(300);
  expect(requests.filter((u) => u.includes("evil.example"))).toEqual([]);
  expect(await page.evaluate(() => (window as any).__pwned)).toBeUndefined();
});

test("“Neu schreiben” starts at once and says it's writing", async ({
  page,
}) => {
  await open(page, de);
  const btn = page.locator("[data-coach-profile-rewrite]");
  await expect(btn).toHaveText("Neu schreiben");
  await btn.click();
  await expect(btn).toHaveText("Wird geschrieben …");
  await expect(btn).toBeDisabled();
  await expect(page.locator("[data-coach-profile-item='me']")).toContainText(
    "Wird geschrieben …",
  );
  expect(await page.evaluate(() => (window as any).__profileRewrites)).toBe(1);
});

test("no profile yet: what it is, and a button to write one", async ({
  page,
}) => {
  await open(page, { ...de, profile: "none" });
  await page.locator("[data-coach-profile-item='me']").click();
  const empty = page.locator("[data-coach-profile-empty]");
  await expect(empty).toContainText("Einmal pro Woche liest dein Sprachmodell");
  await page.locator("[data-coach-profile-write]").click();
  await expect(empty).toContainText("Wird gerade geschrieben");
});

test("a cloud or CLI model: the profile's privacy line names who reads", async ({
  page,
}) => {
  await open(page, { ...de, coachSendsTo: "Anthropic" });
  await expect(page.locator("[data-coach-profile-privacy]")).toHaveText(
    /^Nur für dich\. Anthropic liest dafür die Transkripte/,
  );
});

test("English", async ({ page }) => {
  await open(page, { ...de, lang: "en" });
  await expect(page.locator("[data-coach-profile] h2").first()).toHaveText(
    "Your profile",
  );
  await expect(page.locator("[data-coach-evidence] h2")).toHaveText("Evidence");
});
