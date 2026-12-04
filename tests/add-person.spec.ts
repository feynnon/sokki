import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * "+ Person" (design A, Robin 4 Dec 2026): someone who was in the meeting
 * but said nothing is added by hand: a chip with a crossed-out mic, in the
 * note and the notes mail, never a speaker. All people are invented.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/add-person";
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

async function meeting(page: Page, m1: Record<string, unknown> = {}) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    emails: {
      "Lea Brandt": ["lea@example.com"],
      "Jonas Weber": ["jonas@example.org"],
      "Mika Roth": ["mika.roth@example.org"],
    },
    tags: { voices: [["Mika Roth", "mika.roth@example.org", 2]] },
    m1: { speakers: ["Du", "Lea Brandt", "Jonas Weber"], ...m1 },
    extra: {
      meeting_invited: [{ name: "Mia Sand", email: "mia.sand@example.com" }],
    },
  });
  await page.getByText("Wochenplanung Produkt").first().click();
}

test("an invitee who said nothing is added from the suggestions", async ({
  page,
}) => {
  await meeting(page);
  await page
    .getByRole("button", { name: "Jemanden hinzufügen, der dabei war" })
    .click();
  const card = page.getByRole("dialog", { name: "Wer war noch dabei?" });
  // The invitee first, before typing.
  await expect(card.getByRole("button", { name: /Mia Sand/ })).toContainText(
    "eingeladen · mia.sand@example.com",
  );
  await card.getByRole("textbox", { name: "Name", exact: true }).fill("Mi");
  // Then everyone Sokki knows whose name starts so.
  await expect(card.getByRole("button", { name: /Mika Roth/ })).toBeVisible();
  // The speakers aren't offered: they're in the meeting already.
  await expect(card.getByRole("button", { name: /Lea Brandt/ })).toHaveCount(0);
  await shot(page, "karte");
  // Someone known matches: no address field, Enter takes the first.
  await expect(
    card.getByRole("textbox", { name: "E-Mail-Adressen" }),
  ).toHaveCount(0);

  await card.getByRole("textbox", { name: "Name", exact: true }).press("Enter");
  expect((await args(page, "add_meeting_person"))[0]).toEqual({
    id: "m1",
    name: "Mia Sand",
    emails: ["mia.sand@example.com"],
  });
  const chip = page.getByRole("button", { name: /^Mia Sand$/ });
  await expect(chip).toHaveAttribute(
    "title",
    "War dabei, hat nichts gesagt · bekommt die Notizen an mia.sand@example.com",
  );
  await expect(
    page.getByText(
      "Mia Sand war dabei, ohne zu sprechen, und bekommt die Notizen.",
    ),
  ).toBeVisible();
  await shot(page, "danach");

  // Rückgängig takes her out again.
  await page.getByRole("button", { name: "Rückgängig" }).click();
  expect((await args(page, "remove_meeting_person"))[0]).toEqual({
    id: "m1",
    name: "Mia Sand",
  });
  await expect(chip).toHaveCount(0);
});

test("someone new is typed with an address and added with Enter", async ({
  page,
}) => {
  await meeting(page);
  await page
    .getByRole("button", { name: "Jemanden hinzufügen, der dabei war" })
    .click();
  const card = page.getByRole("dialog", { name: "Wer war noch dabei?" });
  await card
    .getByRole("textbox", { name: "Name", exact: true })
    .fill("Tom Neu");
  const mail = card.getByRole("textbox", { name: "E-Mail-Adressen" });
  await mail.fill("tom@example.net");
  await mail.press("Enter");
  expect((await args(page, "add_meeting_person"))[0]).toEqual({
    id: "m1",
    name: "Tom Neu",
    emails: ["tom@example.net"],
  });
  await expect(page.getByRole("button", { name: /^Tom Neu$/ })).toBeVisible();
});

test("Esc closes the card without adding anyone", async ({ page }) => {
  await meeting(page);
  await page
    .getByRole("button", { name: "Jemanden hinzufügen, der dabei war" })
    .click();
  const card = page.getByRole("dialog", { name: "Wer war noch dabei?" });
  await card.getByRole("textbox", { name: "Name", exact: true }).fill("Tom");
  await page.keyboard.press("Escape");
  await expect(card).toHaveCount(0);
  expect(await args(page, "add_meeting_person")).toEqual([]);
});

test("a person added earlier: card with addresses and Nicht dabei", async ({
  page,
}) => {
  await meeting(page, { present: ["Mika Roth"] });
  await page.getByRole("button", { name: /^Mika Roth$/ }).click();
  const card = page.getByRole("dialog", { name: "Mika Roth" });
  await expect(card.getByText("War dabei, hat nichts gesagt")).toBeVisible();
  await expect(
    card.getByRole("textbox", { name: "E-Mail-Adressen" }),
  ).toHaveValue("mika.roth@example.org");
  await card.getByRole("button", { name: /Nicht dabei/ }).click();
  expect((await args(page, "remove_meeting_person"))[0]).toEqual({
    id: "m1",
    name: "Mika Roth",
  });
  await expect(page.getByRole("button", { name: /^Mika Roth$/ })).toHaveCount(
    0,
  );
});
