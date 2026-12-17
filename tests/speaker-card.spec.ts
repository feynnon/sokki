import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * "Sprecher korrigieren", design B (Robin, 16 Dec 2026: "B ist perfekt!";
 * KNOWN_ISSUES P26): a guessed name is dotted and says how Sokki got it,
 * "Stimmt" confirms it, "Sprecher bearbeiten" changes the person
 * everywhere, "Das war jemand anderes" gives the speaker to someone else in
 * this meeting only and offers the same wrong guess in other meetings. All
 * people and meetings are invented.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/speaker-card";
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

const TRANSCRIPT = [
  "[00:04] Alex Muster: Hallo, schön, dass es klappt. Hörst du mich gut?",
  "[00:07] Jonas Berg: Ja, alles klar, Moment, noch kurz das Headset …",
  "[00:12] Mara Lind: So, jetzt besser. Danke für die Einladung!",
  "[00:16] Alex Muster: Gern. Magst du kurz erzählen, was ihr bei Nordlicht baut?",
  "[00:21] Mara Lind: Klar. Wir sind zwölf Leute in Hamburg und machen Planungssoftware für Solarbetriebe.",
  "[00:34] Mara Lind: Die Angebote schreiben die meisten noch in Excel, da setzen wir an.",
  "[00:41] Alex Muster: Und wo hakt es heute am meisten?",
  "[00:45] Mara Lind: Beim Aufmaß vor Ort. Das dauert pro Kunde fast einen halben Tag.",
  "[01:02] Alex Muster: Verstehe. Und wer entscheidet bei euch über neue Tools?",
  "[01:06] Mara Lind: Am Ende ich, zusammen mit unserer Technikleitung.",
  "[01:15] Mara Lind: Gut, dann warte ich auf euer Angebot.",
].join("\n");

const day = (daysAgo: number) =>
  new Date(Date.now() - daysAgo * 86_400_000).toISOString();
const SAME_GUESS = [
  ["m2", "Erstgespräch Nordlicht", 14, "Meet", 660],
  ["m3", "Demo Planungstool", 11, "Zoom", 1020],
  ["m4", "Rückfragen Angebot", 5, "Meet", 360],
].map(([id, title, ago, app, s]) => ({
  meeting_id: id,
  speaker: "Mara Lind",
  title,
  started_at: day(ago as number),
  source_app: app,
  speech_s: s,
  audio: true,
  guessed: true,
}));

async function meeting(page: Page, summary?: string) {
  await open(page, {
    summary,
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: {
      title: "Kennenlernen Nordlicht",
      source_app: "Meet",
      speakers: ["Alex Muster", "Mara Lind", "Jonas Berg"],
    },
    transcript: TRANSCRIPT,
    extra: {
      meeting_invited: [
        { name: "Jonas Berg", email: "jonas@example.net" },
        { name: "Lea Sommer", email: "lea.sommer@nordlicht.example" },
      ],
    },
    emails: {
      "Mara Lind": ["mara@example.org", "mara.lind@example.com"],
      "Jonas Berg": ["jonas@example.net"],
    },
    naming: {
      m1: {
        "Mara Lind": {
          named_by: "voice",
          invited: false,
          meetings: 4,
          speech_s: 660,
        },
        "Jonas Berg": {
          named_by: "voice",
          invited: true,
          on_list: "invited",
          speech_s: 30,
        },
        "Alex Muster": { named_by: "user", speech_s: 300 },
      },
    },
  });
  await page.getByText("Kennenlernen Nordlicht").first().click();
  await page.getByRole("tab", { name: "Transkript" }).click();
}
const chip = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

test("a guessed name is dotted, says how, and Stimmt makes it the user's", async ({
  page,
}) => {
  await meeting(page);
  await expect(chip(page, "Mara Lind")).toHaveAttribute("data-guessed", "true");
  await expect(chip(page, "Alex Muster")).not.toHaveAttribute(
    "data-guessed",
    /.*/,
  );
  await chip(page, "Mara Lind").click();
  const card = page.getByRole("dialog", { name: "Mara Lind" });
  await expect(card.getByText("Hier erkannt")).toBeVisible();
  await expect(
    card.getByText("Stimme erkannt · nicht eingeladen"),
  ).toBeVisible();
  await expect(
    card.getByRole("button", { name: /Sprecher bearbeiten/ }),
  ).toBeVisible();
  await expect(
    card.getByRole("button", { name: /Das war jemand anderes/ }),
  ).toBeVisible();
  // "Kein Sprecher" is one of the answers in "Das war jemand anderes".
  await expect(card.getByRole("button", { name: /Kein Sprecher/ })).toHaveCount(
    0,
  );
  await shot(page, "B1-karte");

  await card.getByRole("button", { name: "Stimmt", exact: true }).click();
  expect(await args(page, "confirm_meeting_speaker")).toEqual([
    { id: "m1", speaker: "Mara Lind" },
  ]);
  await expect(chip(page, "Mara Lind")).not.toHaveAttribute(
    "data-guessed",
    /.*/,
  );
  // Asked again, Sokki says the user named it.
  await chip(page, "Mara Lind").click();
  await expect(
    page
      .getByRole("dialog", { name: "Mara Lind" })
      .getByText("von dir benannt"),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Stimmt" })).toHaveCount(0);
});

/**
 * Robin, 17 Dec 2026: "Having to say correct each time sucks … let's just
 * use it for speakers that were NOT on the invite list". A voice Sokki
 * named after someone on the invite is no guess: no dots, no "Stimmt"; the
 * one who isn't invited still is.
 */
test("a voice named after an invitee is sure: no dots, no Stimmt", async ({
  page,
}) => {
  await meeting(page);
  await expect(chip(page, "Jonas Berg")).not.toHaveAttribute(
    "data-guessed",
    /.*/,
  );
  await expect(chip(page, "Mara Lind")).toHaveAttribute("data-guessed", "true");
  await chip(page, "Jonas Berg").click();
  const card = page.getByRole("dialog", { name: "Jonas Berg" });
  await expect(card.getByText("Stimme erkannt · eingeladen")).toBeVisible();
  await expect(card.getByText(/nicht eingeladen/)).toHaveCount(0);
  await expect(
    card.getByRole("button", { name: "Stimmt", exact: true }),
  ).toHaveCount(0);
  // The rest of the card stays.
  await expect(
    card.getByRole("button", { name: /Sprecher bearbeiten/ }),
  ).toBeVisible();
  await expect(
    card.getByRole("button", { name: /Das war jemand anderes/ }),
  ).toBeVisible();
  await shot(page, "invited-sure");
  await page.keyboard.press("Escape");
  await chip(page, "Mara Lind").click();
  const guess = page.getByRole("dialog", { name: "Mara Lind" });
  await expect(
    guess.getByText("Stimme erkannt · nicht eingeladen"),
  ).toBeVisible();
  await expect(
    guess.getByRole("button", { name: "Stimmt", exact: true }),
  ).toBeVisible();
  await shot(page, "not-invited-guessed");
});

test("Sprecher bearbeiten: several addresses, one removed, one added, a new name everywhere", async ({
  page,
}) => {
  await meeting(page);
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  const card = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
  await expect(card.getByRole("button", { name: /Kein Sprecher/ })).toHaveCount(
    0,
  );
  await expect(
    card.getByText("Mara Lind · gilt überall, in 4 Meetings"),
  ).toBeVisible();
  await expect(
    card.getByRole("textbox", { name: "E-Mail-Adresse 1" }),
  ).toHaveValue("mara@example.org");
  await expect(
    card.getByRole("textbox", { name: "E-Mail-Adresse 2" }),
  ).toHaveValue("mara.lind@example.com");
  await expect(card.getByText("an 2 Adressen")).toBeVisible();
  await card
    .getByRole("button", { name: "mara.lind@example.com entfernen" })
    .click();
  await expect(card.getByText("an eine Adresse")).toBeVisible();
  await card.getByRole("button", { name: "Weitere E-Mail-Adresse" }).click();
  const added = card.getByRole("textbox", { name: "E-Mail-Adresse 2" });
  await expect(added).toBeFocused();
  await added.fill("mara@nordlicht.example");
  await expect(card.getByText("an 2 Adressen")).toBeVisible();
  await expect(card.getByText("Stimme merken")).toBeVisible();
  // A guessed voice is kept only after "Stimmt": it may be someone else's.
  await expect(
    card.getByRole("checkbox", { name: /Stimme merken/ }),
  ).toBeDisabled();
  await expect(
    card.getByText(
      "Den Namen hat Sokki erkannt, du hast ihn noch nicht bestätigt: erst „Stimmt“, dann kann es die Stimme merken.",
    ),
  ).toBeVisible();
  await expect(
    card.getByText("Bekommt die Zusammenfassung per Mail"),
  ).toBeVisible();
  await shot(page, "B2-bearbeiten");

  // × keeps the rest at once; leaving the addresses (here: back) keeps the
  // new one, for the person everywhere.
  await card.getByRole("button", { name: "Zurück" }).click();
  expect(await args(page, "set_person_emails")).toEqual([
    { name: "Mara Lind", emails: ["mara@example.org"] },
    {
      name: "Mara Lind",
      emails: ["mara@example.org", "mara@nordlicht.example"],
    },
  ]);
  await expect(page.getByText("Hier erkannt")).toBeVisible();

  // A new name is the person's new name in every meeting.
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  const name = page.getByRole("textbox", { name: "Name", exact: true });
  await name.fill("Mara Linde");
  await name.press("Enter");
  expect(await args(page, "rename_person")).toEqual([
    { from: "Mara Lind", to: "Mara Linde" },
  ]);
  await expect(chip(page, "Mara Linde")).toBeVisible();
});

/**
 * Robin, 17 Dec 2026: "Das war kein Sprecher" belongs in "Das war jemand
 * anderes": nobody is the last answer there, below someone new, picked by
 * click or by ↓ and ↩; gone while a name is typed.
 */
test("Das war jemand anderes: Kein Sprecher is the last answer", async ({
  page,
}) => {
  await meeting(page);
  await chip(page, "Mara Lind").click();
  await expect(
    page.getByText("anderer oder kein Sprecher · nur hier"),
  ).toBeVisible();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  const card = page.getByRole("dialog", { name: "Das war jemand anderes" });
  const none = card.getByRole("button", { name: /^Kein Sprecher/ });
  await expect(none).toBeVisible();
  await expect(card.locator("[data-pick]").last()).toHaveAttribute(
    "data-pick",
    "none",
  );
  await expect(
    none.getByText("Nur Echo oder Rauschen: Zeilen aus dem Transkript"),
  ).toBeVisible();
  const search = card.getByRole("textbox", {
    name: "Anderen Sprecher suchen …",
  });
  await search.fill("Ma");
  await expect(none).toHaveCount(0);
  await search.fill("");
  // ↓ to the end, ↩ picks nobody.
  for (let i = 0; i < 8; i++) await search.press("ArrowDown");
  await expect(none.locator("kbd")).toHaveCount(1);
  await shot(page, "B3-kein-sprecher");
  await search.press("Enter");
  expect(await args(page, "not_a_speaker")).toEqual([
    { id: "m1", speaker: "Mara Lind" },
  ]);
  expect(await args(page, "reassign_speaker")).toEqual([]);
});

test("Das war jemand anderes: Jonas spoke here too, one chip, Rückgängig", async ({
  page,
}) => {
  await meeting(page);
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  const card = page.getByRole("dialog", { name: "Das war jemand anderes" });
  await expect(
    card.getByText("statt Mara Lind, nur in diesem Meeting"),
  ).toBeVisible();
  // The speaker's lines are marked while the card is open.
  await expect(page.locator('[data-speaker-mark="preview"]')).toHaveCount(6);
  await expect(card.getByText("Spricht auch hier")).toBeVisible();
  const search = card.getByRole("textbox", {
    name: "Anderen Sprecher suchen …",
  });
  await expect(search).toBeFocused();
  // The guest still missing first, then the invited, everyone, someone new.
  await expect(card.locator("[data-pick]").first()).toHaveAttribute(
    "data-pick",
    "Jonas Berg",
  );
  await expect(card.getByText("Eingeladen", { exact: true })).toBeVisible();
  await expect(card.locator('[data-pick="Lea Sommer"]')).toBeVisible();
  await shot(page, "B3-anderer-sprecher");
  await search.fill("jo");
  await expect(card.locator("[data-pick]").first()).toHaveAttribute(
    "data-pick",
    "Jonas Berg",
  );
  await expect(
    card.getByText(
      "Nur in diesem Meeting. Alle anderen Meetings von Mara Lind bleiben, wie sie sind.",
    ),
  ).toBeVisible();

  await search.press("Enter");
  // One chip at once, the lines renamed, the bar with Rückgängig.
  await expect(chip(page, "Mara Lind")).toHaveCount(0);
  await expect(chip(page, "Jonas Berg")).toHaveCount(1);
  const bar = page.locator("[data-speaker-fix]");
  await expect(bar).toContainText(
    "Mara Lind → Jonas Berg, nur hier: 6 Zeilen.",
  );
  await expect(bar).toContainText("Mara lernt nichts von dieser Stimme.");
  expect(
    (await args(page, "reassign_speaker")).map((a) => [a.id, a.speaker, a.to]),
  ).toEqual([["m1", "Mara Lind", "Jonas Berg"]]);
  await expect(page.getByText("Mara Lind:", { exact: false })).toHaveCount(0);
  // Nothing elsewhere: no offer.
  await expect(page.locator("[data-same-guess]")).toHaveCount(0);
  await shot(page, "B4-nur-hier");

  await bar.getByRole("button", { name: /Rückgängig/ }).click();
  expect(await args(page, "undo_speaker_correction")).toEqual([
    { ids: ["m1"] },
  ]);
  await expect(chip(page, "Mara Lind")).toBeVisible();
  await expect(bar).toHaveCount(0);
});

test("the same guess elsewhere: corrected in every ticked meeting, one undo for all", async ({
  page,
}) => {
  await meeting(page);
  await page.evaluate((g) => ((window as any).__sameGuess = g), SAME_GUESS);
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  await page
    .getByRole("dialog", { name: "Das war jemand anderes" })
    .locator('[data-pick="Jonas Berg"]')
    .click();
  const offer = page.locator("[data-same-guess]");
  await expect(offer).toContainText(
    "Diese Stimme heißt in 3 weiteren Meetings auch Mara Lind. Auch dort korrigieren?",
  );
  await expect(offer.getByRole("checkbox")).toHaveCount(3);
  await expect(offer.getByText("Demo Planungstool")).toBeVisible();
  await expect(offer.getByText(/Zoom · spricht 17 Min\./)).toBeVisible();
  await expect(
    offer.getByRole("button", { name: /In 3 Meetings korrigieren/ }),
  ).toBeVisible();
  await shot(page, "B4-sofort");

  // One unticked: two meetings.
  await offer.getByRole("checkbox", { name: "Rückfragen Angebot" }).uncheck();
  await offer
    .getByRole("button", { name: /In 2 Meetings korrigieren/ })
    .click();
  expect(await args(page, "reassign_speaker_elsewhere")).toEqual([
    {
      members: [
        { meeting_id: "m2", speaker: "Mara Lind" },
        { meeting_id: "m3", speaker: "Mara Lind" },
      ],
      to: "Jonas Berg",
    },
  ]);
  await expect(offer).toHaveCount(0);
  const bar = page.locator("[data-speaker-fix]");
  await expect(bar).toContainText(
    "Mara Lind → Jonas Berg, hier und in 2 weiteren Meetings.",
  );
  const undo = bar.getByRole("button", { name: /Rückgängig \(alle\)/ });
  await expect(undo).toBeVisible();
  // The three summaries follow the new name in the background.
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
  await expect(
    page.getByText("3 Zusammenfassungen werden an den neuen Namen angepasst …"),
  ).toBeVisible();
  await shot(page, "B5-ueberall");

  // ⌘Z does what the button does: every meeting of this correction.
  await page.keyboard.press("Meta+z");
  await expect
    .poll(() => args(page, "undo_speaker_correction"))
    .toEqual([{ ids: ["m1", "m2", "m3"] }]);
  await expect(chip(page, "Mara Lind")).toBeVisible();
});

test("Nur hier keeps the other meetings as they are", async ({ page }) => {
  await meeting(page);
  // An old name nobody recorded may be the user's own word: not ticked.
  await page.evaluate(
    (g) => ((window as any).__sameGuess = g),
    SAME_GUESS.map((g) =>
      g.meeting_id === "m4" ? { ...g, guessed: false } : g,
    ),
  );
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  const search = page.getByRole("textbox", {
    name: "Anderen Sprecher suchen …",
  });
  await search.fill("Tom Kessler");
  // Someone new: no address, the new name.
  await expect(
    page
      .locator('[data-pick="Tom Kessler"]')
      .getByText("Neue Person „Tom Kessler“"),
  ).toBeVisible();
  await search.press("Enter");
  await expect(chip(page, "Tom Kessler")).toBeVisible();
  const offer = page.locator("[data-same-guess]");
  await expect(
    offer.getByRole("checkbox", { name: "Rückfragen Angebot" }),
  ).not.toBeChecked();
  await expect(
    offer.getByRole("button", { name: /In 2 Meetings korrigieren/ }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Nur hier", exact: true }).click();
  await expect(page.locator("[data-same-guess]")).toHaveCount(0);
  expect(await args(page, "reassign_speaker_elsewhere")).toEqual([]);
  await expect(page.locator("[data-speaker-fix]")).toContainText(
    "Mara Lind → Tom Kessler, nur hier: 6 Zeilen.",
  );
});

test("“Speaker 3” is no person's name: not offered, not saved", async ({
  page,
}) => {
  await meeting(page);
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  const search = page.getByRole("textbox", {
    name: "Anderen Sprecher suchen …",
  });
  await search.fill("Speaker 3");
  await expect(page.locator('[data-pick="Speaker 3"]')).toHaveCount(0);
  await search.press("Enter");
  await page.waitForTimeout(200);
  expect(await args(page, "reassign_speaker")).toEqual([]);
  // Nor as a new name in "Sprecher bearbeiten".
  await page.keyboard.press("Escape");
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  await page
    .getByRole("textbox", { name: "Name", exact: true })
    .fill("Sprecher 2");
  await chip(page, "Jonas Berg").click();
  await page.waitForTimeout(200);
  expect(await args(page, "rename_person")).toEqual([]);
});

test("addresses that can't be kept: said, and the new name still goes", async ({
  page,
}) => {
  await meeting(page);
  await page.evaluate(
    () => ((window as any).__fail = { set_person_emails: "locked" }),
  );
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  const card = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
  await card.getByRole("button", { name: "Weitere E-Mail-Adresse" }).click();
  await card
    .getByRole("textbox", { name: "E-Mail-Adresse 3" })
    .fill("mara@nordlicht.example");
  const name = card.getByRole("textbox", { name: "Name", exact: true });
  await name.fill("Mara Linde");
  await name.press("Enter");
  await expect
    .poll(() => args(page, "rename_person"))
    .toEqual([{ from: "Mara Lind", to: "Mara Linde" }]);
  await expect(page.getByText("locked").first()).toBeVisible();
});

test("a correction whose call breaks: the chip and the bar go back", async ({
  page,
}) => {
  await meeting(page);
  await page.evaluate(
    () => ((window as any).__fail = { reassign_speaker: "reject:IPC gone" }),
  );
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  await page
    .getByRole("dialog", { name: "Das war jemand anderes" })
    .locator('[data-pick="Jonas Berg"]')
    .click();
  await expect(chip(page, "Mara Lind")).toBeVisible();
  await expect(page.locator("[data-speaker-fix]")).toHaveCount(0);
});

test("↩ corrects the other meetings only while nothing has the focus", async ({
  page,
}) => {
  await meeting(page);
  await page.evaluate((g) => ((window as any).__sameGuess = g), SAME_GUESS);
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  await page
    .getByRole("dialog", { name: "Das war jemand anderes" })
    .locator('[data-pick="Jonas Berg"]')
    .click();
  const offer = page.locator("[data-same-guess]");
  await expect(offer).toBeVisible();
  // Enter on something focused in the page (a link, a cite, a select)
  // belongs to it: no meeting is renamed (second review, 16 Dec 2026).
  await page.evaluate(() => {
    const link = document.createElement("span");
    link.setAttribute("role", "link");
    link.tabIndex = 0;
    link.textContent = "Quelle";
    link.id = "a-link";
    document.querySelector("[data-same-guess]")?.after(link);
    const pick = document.createElement("select");
    pick.id = "a-select";
    pick.append(new Option("eins"), new Option("zwei"));
    link.after(pick);
  });
  await page.locator("#a-link").focus();
  await page.keyboard.press("Enter");
  await page.locator("#a-select").focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  expect(await args(page, "reassign_speaker_elsewhere")).toEqual([]);
  await expect(offer).toBeVisible();
  // Nothing focused: ↩ does what the button shows.
  await page.evaluate(() => (document.activeElement as HTMLElement)?.blur());
  await page.keyboard.press("Enter");
  await expect
    .poll(() => args(page, "reassign_speaker_elsewhere"))
    .toHaveLength(1);
});

test("a new name typed, then another chip: renamed, and that chip's card opens", async ({
  page,
}) => {
  await meeting(page);
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  await page
    .getByRole("textbox", { name: "Name", exact: true })
    .fill("Mara Linde");
  await chip(page, "Jonas Berg").click();
  await expect
    .poll(() => args(page, "rename_person"))
    .toEqual([{ from: "Mara Lind", to: "Mara Linde" }]);
  await expect(
    page.getByRole("dialog").getByText("Jonas Berg", { exact: true }),
  ).toBeVisible();
});

test("the summary shows the new name once Sokki has rewritten it", async ({
  page,
}) => {
  // Seen in the real app, 16 Dec 2026: the note had the new name, the
  // summary on screen kept the old one until the meeting was opened again.
  await meeting(page, "- Mara Lind baut Planungssoftware für Solarbetriebe.");
  await page.evaluate(() => ((window as any).__summaryFollows = true));
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
  await expect(page.getByText("Mara Lind baut Planungssoftware")).toBeVisible();
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Das war jemand anderes/ }).click();
  await page
    .getByRole("dialog", { name: "Das war jemand anderes" })
    .locator('[data-pick="Jonas Berg"]')
    .click();
  await expect(
    page.getByText("Jonas Berg baut Planungssoftware für Solarbetriebe."),
  ).toBeVisible();
  await expect(page.getByText("Mara Lind baut Planungssoftware")).toHaveCount(
    0,
  );
});

// Design A "Gespeichert ✓ am Feld" (Robin, 17 Dec 2026: "A, top!"): the
// edit view says at the field that a change was kept, only after Sokki
// answered, and a failed save stays with "Nochmal".
test("Gespeichert ✓ at the field once Sokki kept it, then it fades", async ({
  page,
}) => {
  await meeting(page);
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  const card = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
  // Nothing changed, nothing said.
  await expect(card.getByRole("status")).toHaveCount(0);
  // Typing alone saves nothing: only leaving the addresses does.
  await card.getByRole("button", { name: "Weitere E-Mail-Adresse" }).click();
  await card
    .getByRole("textbox", { name: "E-Mail-Adresse 3" })
    .fill("mara@nordlicht.example");
  // Sokki answers slowly: no mark before its answer.
  await page.evaluate(() => ((window as any).__delay = 400));
  await card.getByRole("textbox", { name: "E-Mail-Adresse 1" }).click();
  expect(await args(page, "set_person_emails")).toEqual([]);
  await card.getByRole("textbox", { name: "Name", exact: true }).click();
  expect(await args(page, "set_person_emails")).toEqual([
    {
      name: "Mara Lind",
      emails: [
        "mara@example.org",
        "mara.lind@example.com",
        "mara@nordlicht.example",
      ],
    },
  ]);
  const mark = card.locator('[data-saved="emails"]');
  await expect(mark).toHaveCount(0);
  await expect(mark).toHaveText("Gespeichert", { timeout: 2000 });
  await shot(page, "B2-gespeichert");
  // Fades after 2 s; it stands still while the mouse is on it.
  await mark.hover();
  await page.waitForTimeout(2600);
  await expect(mark).toBeVisible();
  await card.getByRole("textbox", { name: "Name", exact: true }).hover();
  await expect(mark).toHaveCount(0, { timeout: 4000 });
  // The box saves at once, and says so beside it.
  await page.evaluate(() => ((window as any).__delay = 0));
  await card
    .getByRole("checkbox", { name: /Bekommt die Zusammenfassung/ })
    .uncheck();
  await expect(card.locator('[data-saved="mail"]')).toHaveText("Gespeichert");
  // Leaving the view after that sends the addresses no second time.
  await card.getByRole("button", { name: "Zurück" }).click();
  expect(await args(page, "set_person_emails")).toHaveLength(1);
});

test("Nicht gespeichert · Nochmal stays at the field until the retry works", async ({
  page,
}) => {
  await meeting(page);
  await page.evaluate(
    () =>
      ((window as any).__fail = {
        set_person_emails: "locked",
        set_person_mail_opt_out: "locked",
      }),
  );
  await chip(page, "Mara Lind").click();
  await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
  const card = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
  await card
    .getByRole("button", { name: "mara.lind@example.com entfernen" })
    .click();
  const failed = card.locator('[data-not-saved="emails"]');
  await expect(failed).toContainText("Nicht gespeichert");
  await expect(card.locator('[data-saved="emails"]')).toHaveCount(0);
  // No notice on top: the card says it where it happened.
  await expect(page.getByText("locked")).toHaveCount(0);
  // The box goes back and says it wasn't kept.
  const box = card.getByRole("checkbox", {
    name: /Bekommt die Zusammenfassung/,
  });
  // A click, not uncheck(): the box goes back, which uncheck() refuses.
  await box.click();
  await expect(card.locator('[data-not-saved="mail"]')).toBeVisible();
  await expect(box).toBeChecked();
  await shot(page, "B2-nicht-gespeichert");
  // It stays; Nochmal tries again and, once it works, says so.
  await page.waitForTimeout(2500);
  await expect(failed).toBeVisible();
  await page.evaluate(() => ((window as any).__fail = {}));
  await failed.getByRole("button", { name: "Nochmal" }).click();
  await expect(card.locator('[data-saved="emails"]')).toBeVisible();
  await expect(failed).toHaveCount(0);
  expect((await args(page, "set_person_emails")).at(-1)).toEqual({
    name: "Mara Lind",
    emails: ["mara@example.org"],
  });
  await card
    .locator('[data-not-saved="mail"]')
    .getByRole("button", { name: "Nochmal" })
    .click();
  await expect(card.locator('[data-saved="mail"]')).toBeVisible();
  await expect(box).not.toBeChecked();
});
