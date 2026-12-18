import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The chat notice (meeting/chat_notice.rs, meeting/prompt.rs
 * Kind::ChatNotice; Robin's picks 2026-12-06/07): on every recorded call a
 * row top right, "Du nimmst auf" and one button "Im Chat Bescheid geben",
 * the gear to Settings, the X and a bar that runs out to "post nothing".
 * Settings › Meetings: "Jedes Mal fragen · Immer posten · Nie" ("Nie" by
 * default, Robin 2026-12-07: "Wir wollen den User nicht direkt nerven") and
 * the line itself, which the user can change. Headless, with the fake app.
 * Screenshots land in test-results/chat-notice/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/chat-notice";

/** The clear window Rust opens for it (ROW_WIDTH × ROW_HEIGHT). */
const WINDOW = { width: 488, height: 84 };

const openRow = async (
  page: Page,
  lang: "de" | "en",
  app = "Zoom",
  secs = 20,
) => {
  await open(page, {
    lang,
    theme: "dark",
    path: `/src/meeting-prompt/index.html?kind=chat&secs=${secs}&app=${app}`,
  });
  await page.setViewportSize(WINDOW);
};

const calls = (page: Page, command: string) =>
  page.evaluate(
    (c) =>
      ((window as any).__args as [string, any][])
        .filter(([name]) => name === c)
        .map(([, a]) => a),
    command,
  );

const LINE = {
  de: "Ich nehme lokal mit Sokki auf. Wer das nicht möchte, schreibt „stopp“.",
  en: "I'm recording locally with Sokki. If that's not okay, type “stop”.",
};

const ROW = {
  de: { title: "Du nimmst auf", post: "Im Chat Bescheid geben" },
  en: { title: "You're recording", post: "Post it to the chat" },
};

for (const lang of ["de", "en"] as const) {
  test(`chat row: one line, one button, nothing cut (${lang})`, async ({
    page,
  }) => {
    await openRow(page, lang);
    await expect(page.locator(".reminder-time")).toHaveText(ROW[lang].title);
    await expect(
      page.getByRole("button", { name: ROW[lang].post }),
    ).toBeVisible();
    await page.screenshot({ path: `${SHOTS}/row-${lang}.png` });
    if (lang === "de") {
      // The mouse on it: the X shows, the bar stands still.
      await page
        .locator(".reminder-row")
        .hover({ position: { x: 120, y: 20 } });
      await page.waitForTimeout(250);
      await page.screenshot({ path: `${SHOTS}/row-de-hover.png` });
      await page.mouse.move(0, 0);
    }
    const fit = await page.evaluate(() => {
      const row = document
        .querySelector(".reminder-row")!
        .getBoundingClientRect();
      const go = document.querySelector<HTMLElement>(".reminder-go")!;
      const title = document.querySelector<HTMLElement>(".reminder-time")!;
      return {
        w: document.documentElement.scrollWidth,
        right: row.right,
        goCut: go.scrollWidth > go.clientWidth,
        titleCut: title.scrollWidth > title.clientWidth,
      };
    });
    expect(fit.w).toBeLessThanOrEqual(WINDOW.width);
    expect(fit.right).toBeLessThanOrEqual(WINDOW.width);
    expect(fit.goCut).toBe(false);
    expect(fit.titleCut).toBe(false);
  });
}

// No app name in the button: the person knows which call they're in
// (Robin 2026-12-08: "just 'post it to the chat' … The user knows in what
// kind of meeting he is").
test("chat row reads the same in Teams and Meet", async ({ page }) => {
  await openRow(page, "de", "Teams");
  await expect(
    page.getByRole("button", { name: "Im Chat Bescheid geben" }),
  ).toBeVisible();
  await openRow(page, "de", "Meet");
  await expect(
    page.getByRole("button", { name: "Im Chat Bescheid geben" }),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/row-de-meet.png` });
});

test("post, the gear and the X answer it", async ({ page }) => {
  await openRow(page, "de");
  await page.getByRole("button", { name: "Im Chat Bescheid geben" }).click();
  await page
    .getByRole("button", {
      name: "Im Call-Chat Bescheid geben, dass du aufnimmst",
    })
    .click();
  await page.getByRole("button", { name: "Schließen" }).click({ force: true });
  const answers = (await calls(page, "meeting_prompt_answer")).map(
    (a) => a.answer,
  );
  expect(answers.filter((a) => a !== "hold" && a !== "release")).toEqual([
    "post",
    "settings",
    "no",
  ]);
});

test("the bar runs out towards nothing posted", async ({ page }) => {
  await openRow(page, "de", "Zoom", 3);
  await page.waitForTimeout(1600);
  const [bar, track] = await Promise.all([
    page.locator(".countdown-bar").boundingBox(),
    page.locator(".countdown").boundingBox(),
  ]);
  expect(bar!.width).toBeLessThan(track!.width * 0.7);
});

const openSettings = async (page: Page, lang: "de" | "en" = "de") => {
  await open(page, { lang, theme: "dark", section: "meetings" });
  await page
    .getByRole("button", {
      name: lang === "de" ? "Meeting-Einstellungen" : "Meeting settings",
    })
    .click();
  const row = page.locator("#meeting-chat-notice-setting");
  await row.scrollIntoViewIfNeeded();
  return row;
};

const lastSaved = async (page: Page) => {
  const saved = await calls(page, "set_meeting_settings");
  return saved.at(-1)?.settings;
};

test("settings: off by default, the line shown as posted", async ({ page }) => {
  const row = await openSettings(page);
  await expect(row.locator("h3")).toHaveText(
    "Im Call-Chat Bescheid geben, dass du aufnimmst",
  );
  await expect(row.getByRole("textbox")).toHaveValue(LINE.de);
  await expect(row.locator("[data-chat-notice]")).toHaveAttribute(
    "data-chat-notice",
    "never",
  );
  await expect(row.getByText("Nie", { exact: true })).toBeVisible();
  await row.screenshot({ path: `${SHOTS}/settings-de.png` });
  // Open the list, as Robin's pick 3 shows it.
  await row.getByText("Nie", { exact: true }).click();
  await page.waitForTimeout(150);
  await row.screenshot({ path: `${SHOTS}/settings-de-open.png` });
  await page.getByText("Jedes Mal fragen").click();
  await page.waitForTimeout(150);
  expect((await lastSaved(page)).chat_notice).toBe("ask");
});

test("settings: the user's own line is saved, and Sokki's comes back", async ({
  page,
}) => {
  const row = await openSettings(page);
  const field = row.getByRole("textbox");
  await field.fill("Wir nehmen auf.\nEinwände? „stopp“ in den Chat.");
  await field.press("Tab");
  await page.waitForTimeout(150);
  expect((await lastSaved(page)).chat_notice_text).toBe(
    "Wir nehmen auf. Einwände? „stopp“ in den Chat.",
  );
  await row.screenshot({ path: `${SHOTS}/settings-de-own.png` });
  await row
    .getByRole("button", { name: "Sokkis Satz wiederherstellen" })
    .click();
  await page.waitForTimeout(150);
  expect((await lastSaved(page)).chat_notice_text).toBe("");
  await expect(field).toHaveValue(LINE.de);
  // Sokki's own line, unchanged or emptied, saves as "" (it follows the
  // app's language).
  await field.fill("");
  await field.press("Tab");
  await page.waitForTimeout(150);
  await expect(field).toHaveValue(LINE.de);
  expect((await lastSaved(page)).chat_notice_text ?? "").toBe("");
});

test("the chat row's gear lands at the choice and marks it", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  // The page listens once the meetings list is up; emit only then.
  await expect(
    page.getByRole("button", { name: "Meeting-Einstellungen" }),
  ).toBeVisible();
  await page.evaluate(() =>
    (window as any).__emit("open-meeting-settings", { focus: "chat" }),
  );
  const row = page.locator("#meeting-chat-notice-setting");
  await expect(row).toBeInViewport({ timeout: 10_000 });
  await expect(row).toHaveClass(/ring-2/);
  await page.screenshot({ path: `${SHOTS}/settings-de-from-gear.png` });
});

test("workflows: the same choice, off by default", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "workflows" });
  const step = page.locator("[data-workflow='sokki:chat_notice']");
  await expect(step.getByText("Nie", { exact: true })).toBeVisible();
  await step.getByText("Nie", { exact: true }).click();
  await page.getByText("Immer posten").click();
  await page.waitForTimeout(150);
  expect((await lastSaved(page)).chat_notice).toBe("always");
});
