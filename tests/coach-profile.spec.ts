import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * The coach's two pages, "Wer du bist" (every 4 weeks) and "Diese Woche"
 * (every Monday; design "Profil A" 2026-12-02, two pages 2026-12-06): free
 * HTML from the language model, anything goes (scripts, CDN libraries,
 * remote images), shown in a sandboxed `<iframe srcdoc>` without
 * `allow-same-origin`; a citation opens its meeting, a "read more" link and
 * a Claude/ChatGPT chip ask the app to open them; the theme follows the
 * app; an attack page runs but can't reach Sokki. Fake app, invented pages
 * (`WHO_FRAGMENT`, `WEEK_FRAGMENT`, `CHART_FRAGMENT`,
 * tests/profile-attack.html).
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

test("“Wer du bist” comes first: the model's HTML, checked quotes, the evidence below", async ({
  page,
}) => {
  await open(page, de);
  const item = page.locator("[data-coach-profile-item='who']");
  await expect(item).toHaveAttribute("aria-current", "true");
  await expect(item).toContainText("Wer du bist");
  await expect(item).toContainText("alle 4 Wochen · aus 5 Meetings");
  await expect(page.locator("[data-coach-profile-item='week']")).toContainText(
    /Diese Woche.*jeden Montag · /,
  );
  const view = page.locator("[data-coach-profile='who']");
  await expect(view.getByRole("heading", { level: 2 })).toHaveText(
    "Wer du bist",
  );
  await expect(view.locator("[data-coach-profile-meta]")).toContainText(
    /Alle 4 Wochen neu · aus 5 Meetings, .+ · Claude Opus · /,
  );
  // The model's page, in its sandboxed frame.
  const iframe = page.locator("iframe[data-coach-profile-html]");
  await expect(iframe).toHaveAttribute("sandbox", "allow-scripts");
  await expect(frag(page).locator("h3").first()).toHaveText("Kurz gesagt");
  await expect(frag(page).locator("h3")).toContainText([
    "Gleichklang",
    "Chronotyp",
  ]);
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
  // Only the two pages are left (Robin, 8 Dec 2026): no "Belege", no
  // "Noch zu wenig gesehen", no "Du und eine Person".
  await expect(
    page.locator("[data-coach-page] button[data-coach-profile-item]"),
  ).toHaveCount(2);
  for (const gone of [
    "[data-coach-evidence]",
    "[data-coach-few]",
    "[data-coach-person]",
    "[data-coach-pattern]",
    "[data-coach-backfill]",
  ])
    await expect(page.locator(gone)).toHaveCount(0);
  await expect(page.locator("[data-coach-page] section h2")).toHaveText([
    "Profil",
  ]);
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
    "Wer du bist",
  );
  // Nothing was opened: no link, no chat.
  expect(
    await page.evaluate(() => [
      (window as any).__opened,
      (window as any).__asked,
    ]),
  ).toEqual([undefined, undefined]);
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
  await expect(page.locator("[data-coach-profile-item='who']")).toContainText(
    "Wird geschrieben …",
  );
  // Only that page: "Diese Woche" stays as it is.
  await expect(
    page.locator("[data-coach-profile-item='week']"),
  ).not.toContainText("Wird geschrieben");
  await page.locator("[data-coach-profile-item='week']").click();
  await page
    .locator("[data-coach-profile='week'] [data-coach-profile-rewrite]")
    .click();
  expect(
    await page.evaluate(() => (window as any).__profileRewriteKinds),
  ).toEqual(["who", "week"]);
});

test("“Diese Woche”: the week in numbers, three things to try, every Monday", async ({
  page,
}) => {
  await open(page, de);
  await page.locator("[data-coach-profile-item='week']").click();
  const view = page.locator("[data-coach-profile='week']");
  await expect(view.getByRole("heading", { level: 2 })).toHaveText(
    "Diese Woche",
  );
  await expect(view.locator("[data-coach-profile-meta]")).toContainText(
    /^Jeden Montag neu · 5 Meetings, .+ · Claude Opus · /,
  );
  await expect(frag(page).locator("h3")).toHaveText([
    "Kurz gesagt",
    "Diese Woche ausprobieren",
    "Gottman diese Woche",
  ]);
  await expect(frag(page).locator("ol li")).toHaveCount(3);
  await expect(frag(page).locator("a[data-cite]")).toHaveCount(2);
  await expect(
    page.locator("[data-coach-profile-item='week']"),
  ).toHaveAttribute("aria-current", "true");
  await shot(page, "coach-woche");
  // The way back from the settings lands on it.
  await view.locator("[data-coach-profile-settings]").click();
  await page
    .locator("[data-settings-crumb]")
    .getByRole("button", { name: "Zurück zum Coach" })
    .click();
  await expect(page.locator("[data-coach-profile='week']")).toBeVisible();
});

test("a “read more” link and a Claude chip ask the app to open them", async ({
  page,
}) => {
  await open(page, de);
  const link = frag(page).locator(
    "a[data-link='https://de.wikipedia.org/wiki/Big_Five_(Psychologie)']",
  );
  await expect(link).toHaveAttribute("role", "link");
  await expect(link).toHaveAttribute("tabindex", "0");
  await expect(link).toHaveAttribute(
    "title",
    "https://de.wikipedia.org/wiki/Big_Five_(Psychologie)",
  );
  await link.click();
  const claude = frag(page).locator("a[data-ask='claude']");
  await expect(claude).toHaveAttribute("role", "button");
  await expect(claude).toHaveAttribute(
    "title",
    /^Eine Schätzung aus meinen Meetings/,
  );
  await claude.click();
  // By keyboard too.
  await frag(page).locator("a[data-ask='chatgpt']").focus();
  await page.keyboard.press("Enter");
  await expect
    .poll(() => page.evaluate(() => (window as any).__asked?.length ?? 0))
    .toBe(2);
  const q =
    "Eine Schätzung aus meinen Meetings sagt: Offenheit 8 von 10, Gewissenhaftigkeit 5 von 10. Was heißt das für meine Arbeit, und wie belastbar ist so eine Schätzung?";
  expect(
    await page.evaluate(() => [
      (window as any).__opened,
      (window as any).__asked,
    ]),
  ).toEqual([
    ["https://de.wikipedia.org/wiki/Big_Five_(Psychologie)"],
    [
      ["claude", q],
      ["chatgpt", q],
    ],
  ]);
  // The app stayed where it was: the frame only asked.
  await expect(page.locator("[data-section]")).toHaveAttribute(
    "data-section",
    "coach",
  );
  await expect(frag(page).locator("h3").first()).toHaveText("Kurz gesagt");
});

test("a message shaped like a link from outside the frame opens nothing", async ({
  page,
}) => {
  await open(page, de);
  await expect(frag(page).locator("h3").first()).toHaveText("Kurz gesagt");
  await page.evaluate(() => {
    window.postMessage(
      { type: "sokki-link", url: "https://de.wikipedia.org/wiki/OARS" },
      "*",
    );
    window.postMessage({ type: "sokki-ask", chat: "claude", q: "x" }, "*");
  });
  await page.waitForTimeout(300);
  expect(
    await page.evaluate(() => [
      (window as any).__opened,
      (window as any).__asked,
    ]),
  ).toEqual([undefined, undefined]);
});

test("no pages yet: what each is, and a button to write it", async ({
  page,
}) => {
  await open(page, { ...de, profile: "none", week: "none" });
  await page.locator("[data-coach-profile-item='who']").click();
  const empty = page.locator("[data-coach-profile-empty]");
  await expect(empty).toContainText(
    "Alle vier Wochen liest dein Sprachmodell deine letzten 20 Meetings",
  );
  await page.locator("[data-coach-profile-write]").click();
  await expect(empty).toContainText("Wird gerade geschrieben");
  await page.locator("[data-coach-profile-item='week']").click();
  await expect(page.locator("[data-coach-profile-empty]")).toContainText(
    "Jeden Montag liest dein Sprachmodell die letzten sieben Tage",
  );
  await expect(page.locator("[data-coach-profile-item='week']")).toContainText(
    "Noch nicht geschrieben",
  );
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
    "Who you are",
  );
  await expect(page.locator("[data-coach-profile-item='week']")).toContainText(
    "This week",
  );
  await expect(page.locator("[data-coach-page] section h2")).toHaveText([
    "Profile",
  ]);
});
