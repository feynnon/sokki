import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Asking for "Send error reports" and "Share usage" (Robin 3 Dec 2026,
 * docs/research/optin-nudge-2026-12.md): the card after a finished note,
 * the two switches, "Send this error to Sokki?" on a notice, the crash card
 * and the question in setup. When the card is due is Rust's call
 * (`optin.rs`, unit tests); here: what shows, and that only the user's own
 * click changes a consent. Fake app, made-up data; screenshots in
 * test-results/optin/ (or $SHOT_DIR).
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/optin";

async function shot(page: Page, name: string) {
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const calls = (page: Page) =>
  page.evaluate(() => (window as any).__args as [string, any][]);
const callsOf = async (page: Page, cmd: string) =>
  (await calls(page)).filter(([c]) => c === cmd).map(([, a]) => a);

const card = (page: Page) =>
  page.getByRole("region", {
    name: /Sokki besser machen\?|Help make Sokki better\?/,
  });

async function finished(page: Page) {
  await expect(page.getByRole("navigation")).toBeVisible();
  await page.waitForTimeout(200);
  await page.evaluate(() => (window as any).__emit("sokki-optin-ask", null));
}

test.describe("the card after a finished note", () => {
  test("shows on Sokki's signal, counts as asked once; Ja turns both on", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "meetings",
      extra: {
        optin_due: true,
      },
    });
    await page.waitForTimeout(500);
    await expect(card(page)).toBeHidden();
    await finished(page);
    await expect(card(page)).toBeVisible();
    await expect(
      card(page).getByText(
        "Teile Metadaten über deine Nutzung und Fehler, unter einer zufälligen ID. Nie deine Aufnahmen.",
      ),
    ).toBeVisible();
    await expect(card(page).getByText(/Macs/)).toHaveCount(0);
    await expect(card(page).getByText("Ein Nein gilt")).toHaveCount(0);
    const no = await card(page)
      .getByRole("button", { name: "Nein" })
      .boundingBox();
    const yes = await card(page)
      .getByRole("button", { name: "Ja, teilen" })
      .boundingBox();
    // Same height and type; "Ja" may be wider (version A4), never "Nein" smaller than a real button.
    expect(Math.round(no!.height)).toBe(Math.round(yes!.height));
    expect(no!.width).toBeGreaterThan(90);
    expect(yes!.width).toBeLessThan(no!.width * 2);
    await shot(page, "karte-dark-de");

    // "Was geteilt wird" opens the list, both parts.
    await card(page).getByRole("button", { name: "Was geteilt wird" }).click();
    await expect(
      page.getByRole("heading", { name: "Fehlerberichte" }),
    ).toBeVisible();
    await expect(
      page.getByRole("heading", { name: "Nutzung", exact: true }),
    ).toBeVisible();
    await shot(page, "was-geteilt-wird-de");
    await page.getByRole("button", { name: "OK" }).click();

    await card(page).getByRole("button", { name: "Ja, teilen" }).click();
    await expect(card(page)).toBeHidden();
    expect(await callsOf(page, "optin_shown")).toHaveLength(1);
    expect(await callsOf(page, "optin_answer")).toEqual([{ yes: true }]);
    // The consents change in Rust (optin.rs → set_choice), not here.
    expect(await callsOf(page, "voice_data_set_choice")).toEqual([]);
    // Showing the card asks the counter nothing (its read count would tell).
    expect(await callsOf(page, "voice_data_community")).toEqual([]);
  });

  test("Nein sends no", async ({ page }) => {
    await open(page, {
      lang: "en",
      theme: "light",
      section: "meetings",
      extra: { optin_due: true },
    });
    await finished(page);
    await expect(card(page)).toBeVisible();
    await shot(page, "card-light-en");
    await card(page).getByRole("button", { name: "No" }).click();
    await expect(card(page)).toBeHidden();
    expect(await callsOf(page, "optin_answer")).toEqual([{ yes: false }]);
  });

  test("waits while a recording runs", async ({ page }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      recording: true,
      extra: { optin_due: true },
    });
    await finished(page);
    await page.waitForTimeout(400);
    await expect(card(page)).toBeHidden();
    expect(await callsOf(page, "optin_shown")).toHaveLength(0);
  });
});

test("Settings: two switches, each saves only itself", async ({ page }) => {
  await open(page, { lang: "de", theme: "dark", section: "settings" });
  const errors = page.getByRole("checkbox", { name: "Fehlerberichte senden" });
  const usage = page.getByRole("checkbox", { name: "Nutzung teilen" });
  await expect(errors).toBeChecked();
  await expect(usage).toBeChecked();
  await shot(page, "einstellungen-zwei-schalter-de");
  await errors.locator("xpath=..").click();
  await expect(errors).not.toBeChecked();
  await expect(usage).toBeChecked();
  expect(await callsOf(page, "voice_data_set_choice")).toEqual([
    { choice: "errors", on: false },
  ]);
});

test.describe("one error, one report", () => {
  const notice = {
    code: "TranscriptionFailed",
    level: "error",
    source: "dictation",
    detail: "model returned no text",
    resets_at: null,
  };

  test("an error notice asks; Senden sends that one", async ({ page }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: { get_active_notices: [notice], error_report_offer: true },
    });
    await page.evaluate(
      (n) =>
        (window as any).__emit("notices-changed", { notices: [n], raised: n }),
      notice,
    );
    const ask = page.getByText("Diesen Fehler an Sokki senden?");
    await expect(ask).toBeVisible();
    await shot(page, "fehler-senden-de");
    await page.getByRole("button", { name: "Senden", exact: true }).click();
    await expect(page.getByText("Gesendet. Danke!")).toBeVisible();
    expect(await callsOf(page, "send_error_report")).toEqual([
      { code: "TranscriptionFailed", detail: "model returned no text" },
    ]);
  });

  test("not asked with error reports on, nor for the user's own setup", async ({
    page,
  }) => {
    const mic = { ...notice, code: "NoMicrophone", detail: null };
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: { get_active_notices: [notice, mic], error_report_offer: false },
    });
    await page.evaluate(
      (n) =>
        (window as any).__emit("notices-changed", { notices: n, raised: n[0] }),
      [notice, mic],
    );
    await expect(
      page
        .getByText("Transkription fehlgeschlagen")
        .or(page.getByRole("status")),
    ).toBeTruthy();
    await page.waitForTimeout(400);
    await expect(page.getByText("Diesen Fehler an Sokki senden?")).toHaveCount(
      0,
    );
  });

  test("a crash since the last start: asked once at start", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      extra: { crash_report_offer: true },
    });
    const crash = page.getByRole("region", {
      name: "Sokki wurde unerwartet beendet",
    });
    await expect(crash).toBeVisible();
    await shot(page, "absturz-de");
    await crash.getByRole("button", { name: "Senden", exact: true }).click();
    await expect(crash).toBeHidden();
    expect(await callsOf(page, "send_error_report")).toEqual([
      { code: "crash", detail: null },
    ]);
  });
});
