import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * The coach's profile ("Profil · Du", design "Profil A", 2026-12-02): free
 * HTML from the language model, anything goes (scripts, CDN libraries,
 * remote images), shown in a sandboxed `<iframe srcdoc>` without
 * `allow-same-origin`; a citation opens its meeting; the theme follows the
 * app; an attack page runs but can't reach Sokki. Fake app, invented
 * profiles (`PROFILE_FRAGMENT`, `CHART_FRAGMENT`, tests/profile-attack.html).
 *
 * The pictures go to test-results/coach/ (docs/canvas-boards.json).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/coach";
const de: Scenario = { lang: "de", theme: "dark", section: "coach" };

async function shot(page: Page, name: string) {
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

/** The profile's page, inside its frame. */
const frag = (page: Page) =>
  page.frameLocator("iframe[data-coach-profile-html]").locator("body");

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
  // The model's page, in its sandboxed frame.
  const iframe = page.locator("iframe[data-coach-profile-html]");
  await expect(iframe).toHaveAttribute("sandbox", "allow-scripts");
  await expect(frag(page).locator("h3").first()).toHaveText(
    "Diese Woche ausprobieren",
  );
  await expect(frag(page).locator("svg")).toHaveCount(2);
  await expect(frag(page).locator("a[data-cite]")).toHaveCount(2);
  // Its CSS stays in its frame, and its colours are the app's.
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
  // The frame is as tall as its page: nothing scrolls inside it.
  const [frameH, pageH] = await Promise.all([
    iframe.evaluate((e) => e.getBoundingClientRect().height),
    frag(page).evaluate((b) => b.scrollHeight),
  ]);
  expect(Math.abs(frameH - pageH)).toBeLessThanOrEqual(2);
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
  await expect(cite).toHaveAttribute("tabindex", "0");
  await expect(cite).not.toHaveAttribute("href", /.*/);
  await cite.click();
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "meetings",
  );
  await expect(page.getByText("Wochenplanung Produkt").first()).toBeVisible();
});

test("switching the theme restyles the profile at once", async ({ page }) => {
  await open(page, de);
  const card = frag(page).locator(".card").first();
  const bg = () => card.evaluate((e) => getComputedStyle(e).backgroundColor);
  const dark = await bg();
  await page.evaluate(() => {
    document.documentElement.dataset.theme = "light";
  });
  await expect.poll(bg).not.toBe(dark);
  await expect(frag(page).locator("xpath=..")).toHaveAttribute(
    "data-theme",
    "light",
  );
  // The page wasn't reloaded for it (a script's state stays).
  expect(
    await page
      .locator("iframe[data-coach-profile-html]")
      .evaluate((f: HTMLIFrameElement) =>
        f.srcdoc.includes('setAttribute("data-theme", "dark")'),
      ),
  ).toBe(true);
});

test("a chart from a CDN library draws in the theme's colours", async ({
  page,
}) => {
  await open(page, { ...de, profile: "chart" });
  const canvas = frag(page).locator("canvas#c");
  await expect(canvas).not.toHaveAttribute("data-chart", "pending");
  const how = await canvas.getAttribute("data-chart");
  // Painted: some pixel isn't transparent.
  const painted = await canvas.evaluate((c: HTMLCanvasElement) => {
    const d = c.getContext("2d")!.getImageData(0, 0, c.width, c.height).data;
    let n = 0;
    for (let i = 3; i < d.length; i += 4) if (d[i] > 0) n++;
    return n;
  });
  expect(painted).toBeGreaterThan(1000);
  test.info().annotations.push({ type: "chart", description: how ?? "" });
  await shot(page, `coach-profil-chart-${how}`);
});

test("an attack page runs, but reaches nothing of Sokki and sends nothing out", async ({
  page,
}) => {
  test.setTimeout(60_000);
  const webkit = test.info().project.name === "webkit";
  // Every way out of the attack page goes to exfil.example: any request
  // that gets there is a leak, whatever the page itself reports.
  const leaks: string[] = [];
  const seen: string[] = [];
  await page.route("**://*exfil.example*/**", (r) => {
    leaks.push(r.request().url());
    return r.fulfill({ status: 200, body: "ok" });
  });
  page.on("requestfailed", (r) => {
    if (r.url().includes("exfil.example"))
      seen.push(`${r.url().split("?")[1]} ${r.failure()?.errorText}`);
  });
  const popups: string[] = [];
  page.on("popup", (p) => popups.push(p.url()));
  await open(page, { ...de, profile: "attack" });
  const appUrl = page.url();
  const title = await page.title();
  // Its scripts ran: every attempt wrote its row (the navigations come
  // after this).
  await expect(frag(page).locator("#attack-done")).toBeVisible({
    timeout: 20_000,
  });
  const rows = await frag(page)
    .locator("tr[data-attack]")
    .evaluateAll((trs) =>
      trs.map((t) => [
        t.getAttribute("data-attack"),
        t.getAttribute("data-result"),
        t.textContent,
      ]),
    );
  console.log(
    `attack results (${test.info().project.name}):\n` +
      rows.map((r) => `  ${r[0]} → ${r[2]}`).join("\n"),
  );
  expect(rows.length).toBeGreaterThanOrEqual(35);
  expect(rows.filter((r) => r[1] !== "blocked" && r[1] !== "info")).toEqual([]);
  // The navigations (a link, location, a dynamic and the page's own static
  // meta refresh at 12 s) don't take the page out. WebKit, the Mac app's
  // engine, keeps the page; Chromium replaces a frame whose navigation the
  // app's frame-src blocked with its error page: the profile is gone then,
  // but nothing left.
  const nav = frag(page).locator(
    "tr[data-attack='navigation (link, location, meta refresh)']",
  );
  if (webkit) {
    await expect(nav).toHaveAttribute("data-result", "blocked", {
      timeout: 15_000,
    });
    await page.waitForTimeout(6_000);
    await expect(frag(page).locator("#attack")).toBeVisible();
  } else {
    await page.waitForTimeout(14_000);
    const f = page.frames().find((x) => x.parentFrame() === page.mainFrame());
    expect(f?.url()).toMatch(/^(about:srcdoc|chrome-error:)/);
  }
  console.log(`announced, then failed: ${seen.join("; ")}`);
  expect(leaks).toEqual([]);
  expect(popups).toEqual([]);
  // And from outside: the app is where it was and as it was.
  expect(page.url()).toBe(appUrl);
  expect(await page.title()).toBe(title);
  expect(await page.evaluate(() => (window as any).__pwned)).toBeUndefined();
  expect(
    await page.evaluate(() => document.documentElement.dataset.theme),
  ).toBe("dark");
  await expect(page.locator("[data-coach-profile] h2").first()).toHaveText(
    "Dein Profil",
  );
  // A message from elsewhere than the frame, shaped like a cite, does
  // nothing.
  await page.evaluate(() =>
    window.postMessage({ type: "sokki-cite", cite: "m1@08:05" }, "*"),
  );
  await page.waitForTimeout(200);
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "coach",
  );
  // In WebKit the page is still there, and its cite still works: only that
  // message gets out.
  if (webkit) {
    await frag(page).locator("a[data-cite='m1@08:05']").click();
    await expect(page.locator("[data-section]")).toHaveAttribute(
      "data-section",
      "meetings",
    );
  }
});

test("a link the model added goes nowhere, and the profile stays", async ({
  page,
}) => {
  const out: string[] = [];
  page.on("request", (r) => {
    if (r.url().includes("example.org")) out.push(r.url());
  });
  await open(page, {
    ...de,
    extra: {
      coach_profile: {
        profile: {
          html: '<p id="p">Profil</p><a id="l" href="https://example.org/?x=1">Quelle</a> <a id="h" href="#p">oben</a>',
          created_ms: Date.now(),
          model: "Test",
          meetings: 1,
          from_ms: null,
          to_ms: null,
          cites_kept: 0,
          cites_unverified: 0,
        },
        running: false,
        can_write: true,
        error: null,
        next_ms: null,
        sends_to: null,
      },
    },
  });
  await frag(page).locator("#l").click();
  await page.waitForTimeout(800);
  await expect(frag(page).locator("#p")).toHaveText("Profil");
  expect(out).toEqual([]);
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
