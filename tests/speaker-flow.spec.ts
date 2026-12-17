import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Ablauf 3 (Robin, 29 Nov 2026): a speaker given to someone who spoke too
 * is merged, the voice is checked before Sokki learns from it, and
 * "Rückgängig" undoes it; "Gesendet" lists who got the notes and sends to
 * people named afterwards. All people are invented.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/speaker-flow";
const shot = async (page: Page, name: string) => {
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
};
const args = (page: Page, cmd: string) =>
  page.evaluate(
    (cmd) =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === cmd)
        .map(([, a]) => a),
    cmd,
  );
const calls = (page: Page) =>
  page.evaluate(() => (window as any).__calls as string[]);

const emails = {
  "Lea Brandt": ["lea@example.com"],
  "Jonas Weber": ["jonas@example.org"],
  "Mia Sand": ["mia.sand@example.com"],
};
const proposals = [
  {
    speaker: "Speaker 3",
    candidates: [
      { name: "Lea Brandt", email: "lea@example.com", source: "voice" },
    ],
  },
];

async function meeting(
  page: Page,
  speakers: string[],
  extra: Record<string, unknown> = {},
) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    emails,
    m1: { speakers },
    extra: { meeting_speaker_proposals: proposals, ...extra },
  });
  await page.getByText("Wochenplanung Produkt").first().click();
}

test("a split voice given to Lea: merged, learned, and undone", async ({
  page,
}) => {
  await meeting(page, ["Du", "Lea Brandt", "Jonas Weber", "Speaker 3"]);
  // A dot says who gets the notes: green with an address, empty without.
  await expect(
    page.getByRole("button", { name: "Lea Brandt", exact: true }),
  ).toHaveAttribute("title", "Bekommt die Notizen an lea@example.com");
  await page.getByRole("button", { name: "Lea?" }).click();
  const card = page.getByRole("dialog", { name: "Speaker 3 ist …" });
  // Who it may be: the same voice first, then who else spoke, then you.
  const rows = card.getByRole("button").filter({ hasNotText: /^$/ });
  await expect(rows.filter({ hasText: "gleiche Stimme" })).toHaveCount(1);
  await expect(rows.filter({ hasText: "spricht auch hier" })).toHaveCount(1);
  await expect(rows.filter({ hasText: "du selbst" })).toHaveCount(1);
  await card.getByRole("button", { name: /Lea Brandt/ }).click();

  // The voice is checked before the speaker is renamed.
  const order = (await calls(page)).filter(
    (c) => c === "learn_voice_sample" || c === "name_voice",
  );
  expect(order).toEqual(["learn_voice_sample", "name_voice"]);
  expect((await args(page, "learn_voice_sample"))[0]).toEqual({
    id: "m1",
    speaker: "Speaker 3",
    name: "Lea Brandt",
  });
  await expect(
    page.getByText("Speaker 3 mit Lea Brandt zusammengeführt."),
  ).toBeVisible();
  await expect(page.getByText("Stimme dazugelernt.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Speaker 3" })).toHaveCount(0);
  await shot(page, "zusammengefuehrt");

  await page.getByRole("button", { name: "Rückgängig" }).click();
  expect((await args(page, "undo_naming"))[0]).toEqual({
    id: "m1",
    speaker: "Speaker 3",
    name: "Lea Brandt",
  });
});

test("a voice that sounds like someone else is merged, not learned", async ({
  page,
}) => {
  await meeting(page, ["Du", "Lea Brandt", "Jonas Weber", "Speaker 3"], {
    learn_voice_sample: {
      learned: false,
      closer_to: "Jonas Weber",
      reason: "closer",
    },
  });
  await page.getByRole("button", { name: "Lea?" }).click();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: /Lea Brandt/ })
    .click();
  await expect(
    page.getByText("Klingt eher wie Jonas Weber: nicht dazugelernt."),
  ).toBeVisible();
});

test("a named speaker's name can be corrected in the card", async ({
  page,
}) => {
  await meeting(page, ["Du", "Lea Brandt", "Jonas Weber"]);
  await page.getByRole("button", { name: "Jonas Weber", exact: true }).click();
  // A typo in the person's name is fixed for the person, everywhere
  // ("Sprecher bearbeiten", design B, Robin 16 Dec 2026).
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  const name = page.getByRole("textbox", { name: "Name", exact: true });
  await expect(name).toHaveValue("Jonas Weber");
  await expect(
    page.getByRole("textbox", { name: "E-Mail-Adresse 1" }),
  ).toHaveValue("jonas@example.org");
  await name.fill("Jonas Webers");
  await name.press("Enter");
  expect(await args(page, "rename_person")).toEqual([
    { from: "Jonas Weber", to: "Jonas Webers" },
  ]);
  await expect(
    page.getByRole("button", { name: "Jonas Webers", exact: true }),
  ).toBeVisible();
});

test("Gesendet: who got it, who came later (Nachsenden), who got nothing", async ({
  page,
}) => {
  const at = new Date(new Date().setHours(10, 41, 0, 0)).toISOString();
  await meeting(
    page,
    ["Du", "Lea Brandt", "Jonas Weber", "Mia Sand", "Speaker 4"],
    {
      meeting_mail_preview: {
        event: "Wochenplanung Produkt",
        to: [
          { name: "Lea Brandt", email: "lea@example.com" },
          { name: "Jonas Weber", email: "jonas@example.org" },
          { name: "Mia Sand", email: "mia.sand@example.com" },
        ],
        skipped: [{ who: "Du", why: "me" }],
        subject: "Notizen",
        body: "",
        problem: null,
        mailed: {
          at,
          to: ["lea@example.com", "jonas@example.org"],
          auto: true,
        },
        sending: false,
      },
    },
  );
  // "Gesendet", no count (Robin, 29 Nov).
  const sent = page.getByRole("button", { name: "Gesendet", exact: true });
  await expect(sent).toBeVisible();
  await sent.click();
  const list = page.getByRole("dialog", { name: "Gesendet" });
  await expect(list.getByText("lea@example.com")).toBeVisible();
  await expect(list.getByText("Danach benannt")).toBeVisible();
  await expect(list.getByText("noch ohne Namen")).toBeVisible();
  await expect(list.getByText("du selbst")).toBeVisible();
  await expect(
    list.getByText("Zusammenfassung, Aufgaben, Transkript (Datei)"),
  ).toBeVisible();
  await shot(page, "gesendet-liste");
  await list.getByRole("button", { name: "Nachsenden" }).click();
  expect((await args(page, "meeting_mail_send_to"))[0]).toEqual({
    id: "m1",
    emails: ["mia.sand@example.com"],
  });
});

test("the meeting shortcut sits in its button, the file shortcut in the menu", async ({
  page,
}) => {
  await open(page, { lang: "de", theme: "dark", section: "meetings" });
  const start = page.getByRole("button", { name: /^Meeting starten/ });
  await expect(start.locator("kbd")).toHaveCount(1);
  await page.getByRole("button", { name: "Weitere Aufnahmen" }).click();
  await expect(page.getByRole("menu").locator("kbd")).toHaveText("⌘O");
});

test('"Kein Sprecher": the echo leaves the transcript, Rückgängig brings it back', async ({
  page,
}) => {
  await meeting(page, ["Du", "Lea Brandt", "Jonas Weber", "Speaker 3"], {
    not_a_speaker: 6,
  });
  await page.getByRole("button", { name: "Lea?" }).click();
  const card = page.getByRole("dialog", { name: "Speaker 3 ist …" });
  await expect(
    card.getByRole("button", { name: /Kein Sprecher/ }),
  ).toBeVisible();
  await shot(page, "kein-sprecher-karte");
  // ⌫ in the empty name field does the same as the click.
  await card.getByRole("textbox", { name: "Name" }).press("Backspace");
  expect((await args(page, "not_a_speaker"))[0]).toEqual({
    id: "m1",
    speaker: "Speaker 3",
  });
  await expect(page.getByRole("button", { name: "Lea?" })).toHaveCount(0);
  await expect(
    page.getByText(
      "Speaker 3 ist kein Sprecher: 6 Zeilen aus dem Transkript genommen.",
    ),
  ).toBeVisible();
  await shot(page, "kein-sprecher-danach");
  await page.getByRole("button", { name: "Rückgängig" }).click();
  expect((await args(page, "undo_naming"))[0]).toEqual({
    id: "m1",
    speaker: "Speaker 3",
    name: "",
  });
});

test('the user\'s own chip has no "Kein Sprecher"', async ({ page }) => {
  await meeting(page, ["Du", "Lea Brandt", "Speaker 3"]);
  await page.getByRole("button", { name: "Du", exact: true }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await expect(page.getByText("Kein Sprecher")).toHaveCount(0);
});
