import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Sokki's window as the Windows build shows it, in a browser with a fake
 * app behind it (`os: "windows"` in the fake's os plugin). No Windows PC and
 * nothing on screen: headless Chromium. The real Windows app is built and
 * run on a GitHub Windows runner (docs/windows.md).
 *
 * Screenshots land in test-results/windows/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/windows";

async function shot(page: Page, name: string) {
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

test.describe("Windows build", () => {
  test("starts without errors; meetings, Ctrl shortcuts", async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await open(page, { lang: "de", theme: "dark", os: "windows" });
    const nav = page.getByRole("navigation");
    await expect(nav).toBeVisible();
    // Meetings record the call through WASAPI loopback (KNOWN_ISSUES W4).
    await expect(nav.getByRole("button", { name: /^Meetings/ })).toHaveCount(1);
    // Workflows run in Git Bash and call the `sokki` command (W9, 10 Dec).
    await expect(nav.getByRole("button", { name: /^Workflows/ })).toHaveCount(
      1,
    );
    // No Mac key symbols anywhere in the sidebar.
    await expect(nav).not.toContainText("⌘");
    await shot(page, "start-dark");
    expect(errors).toEqual([]);
  });

  test("meetings: the list and a note, 'PC' instead of 'Mac'", async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await open(page, { lang: "de", theme: "dark", os: "windows" });
    await page
      .getByRole("navigation")
      .getByRole("button", { name: /^Meetings/ })
      .click();
    await page.waitForTimeout(500);
    await shot(page, "meetings-dark");
    // Texts that say "Mac" on the Mac say "PC" here (src/i18n/windows.ts).
    await expect(page.locator("body")).not.toContainText(/\bMac\b/);
    expect(errors).toEqual([]);
  });

  test("meeting settings and settings: nothing only a Mac has", async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.setViewportSize({ width: 1120, height: 720 });
    await open(page, {
      lang: "de",
      theme: "dark",
      os: "windows",
      section: "meetings",
    });
    await page.getByRole("button", { name: "Meeting-Einstellungen" }).click();
    await page.waitForTimeout(400);
    await page.screenshot({
      path: `${SHOTS}/meeting-settings-dark.png`,
      fullPage: true,
    });
    // No Mac calendar row (EventKit), no "PC" where a Mac-only thing was;
    // classic Outlook's calendar instead, one click to connect.
    await expect(page.locator("body")).not.toContainText(/\bMac\b/);
    await expect(page.locator("body")).not.toContainText(/Kalender des PC/);
    await expect(
      page.getByText("Termine aus Outlook auf diesem PC. Nicht verbunden."),
    ).toBeVisible();
    // The reminder's line and the calendar's row each have the button.
    await expect(
      page.getByText("Sokki liest den Outlook-Kalender noch nicht."),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Kalender erlauben" }),
    ).toHaveCount(2);
    // Screen videos are on Windows too (GDI and Media Foundation).
    await expect(page.getByText("Bildschirmvideos behalten")).toBeVisible();
    // The call chat and the names from the call need the Mac's
    // Accessibility.
    for (const mac of [
      "Im Call-Chat Bescheid geben",
      "Namen aus dem Call",
    ])
      await expect(page.locator("body")).not.toContainText(mac);
    await open(page, {
      lang: "de",
      theme: "dark",
      os: "windows",
      section: "settings",
    });
    await page.waitForTimeout(400);
    await page.screenshot({
      path: `${SHOTS}/settings-dark.png`,
      fullPage: true,
    });
    await expect(page.locator("body")).not.toContainText(/\bMac\b/);
    // Autocorrect is on Windows too, without Office (it fixes on its own).
    await expect(
      page.getByText("Tippfehler beim Tippen korrigieren"),
    ).toBeVisible();
    await expect(page.locator("body")).toContainText(
      "Word und Outlook korrigieren selbst",
    );
    await expect(page.locator("body")).not.toContainText("macOS");
    expect(errors).toEqual([]);
  });

  test("workflows: the page, 'PC' instead of 'Mac'", async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.setViewportSize({ width: 1120, height: 720 });
    await open(page, {
      lang: "de",
      theme: "dark",
      os: "windows",
      section: "workflows",
    });
    await expect(
      page.getByRole("heading", { name: /^Workflows/ }).first(),
    ).toBeVisible();
    await page.waitForTimeout(400);
    await page.screenshot({
      path: `${SHOTS}/workflows-dark.png`,
      fullPage: true,
    });
    await expect(page.locator("body")).not.toContainText(/\bMacs?\b/);
    await expect(page.locator("body")).not.toContainText("⌘");
    // The call-chat notice needs macOS Accessibility.
    await expect(page.locator("body")).not.toContainText(
      "Im Meeting-Chat Bescheid geben",
    );
    expect(errors).toEqual([]);
  });

  test("first run: what for, dictation and meetings", async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await open(page, {
      lang: "de",
      theme: "dark",
      os: "windows",
      firstRun: true,
      setup: { saved: { step: "purpose" } },
    });
    await expect(
      page.getByRole("heading", { name: "Wofür nutzt du Sokki?" }),
    ).toBeVisible();
    await expect(
      page.getByText("Auf Wunsch läuft alles lokal auf deinem PC."),
    ).toBeVisible();
    const card = (name: RegExp) => page.getByRole("button", { name });
    await expect(card(/^Diktieren/)).toHaveCount(1);
    await expect(card(/^Meetings/)).toHaveCount(1);
    // Autocorrect needs no permission on Windows; Meetings needs only the
    // microphone (no System Audio permission on Windows).
    await expect(card(/^Tippfehler korrigieren/)).toHaveCount(1);
    await expect(card(/^Tippfehler korrigieren/)).not.toContainText(
      "Bedienungshilfen",
    );
    await expect(card(/^Workflows/)).toHaveCount(1);
    await expect(card(/^Meetings/)).not.toContainText("Systemton");
    await shot(page, "purpose-dark");
    expect(errors).toEqual([]);
  });

  test("first run: the calendar is Outlook's", async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await open(page, {
      lang: "de",
      theme: "dark",
      os: "windows",
      firstRun: true,
      setup: { saved: { step: "calendar" } },
    });
    await expect(
      page.getByRole("button", { name: "Outlook-Kalender verbinden" }),
    ).toBeVisible();
    await expect(page.locator("body")).not.toContainText(/\bMac\b/);
    await shot(page, "calendar-dark");
    // Connected: the button gives way to the line that says so.
    await page.evaluate(() => {
      (window as any).__outlook = "allowed";
    });
    await page
      .getByRole("button", { name: "Outlook-Kalender verbinden" })
      .click();
    await expect(page.getByText("Outlook-Kalender verbunden")).toBeVisible();
    expect(errors).toEqual([]);
  });

  test("first run: setup", async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await open(page, {
      lang: "de",
      theme: "dark",
      os: "windows",
      firstRun: true,
      setup: {},
    });
    await page.waitForTimeout(500);
    await shot(page, "setup-dark");
    expect(errors).toEqual([]);
  });
});
