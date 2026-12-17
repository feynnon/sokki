import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Speakers with real names (board card speaker-names): the Sprecher page
 * (design C) and the names Sokki proposes in a meeting. All people are
 * invented.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/speakers";

async function shot(page: Page, name: string) {
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const args = (page: Page, cmd: string) =>
  page.evaluate(
    (cmd) =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === cmd)
        .map(([, a]) => a),
    cmd,
  );

test.describe("Sprecher page", () => {
  test("a voice without a name: suggestion, what it said, name it", async ({
    page,
  }) => {
    await open(page, { lang: "de", theme: "dark", section: "speakers" });
    // A page of Einstellungen since Leiste 1 (Robin 2026-12-08).
    await expect(
      page.locator('[data-settings-section="people"]'),
    ).toHaveAttribute("aria-current", "page");
    await expect(page.locator("[data-crumbs]")).toHaveText(
      /Einstellungen.*Personen/,
    );
    await expect(
      page.getByRole("heading", { name: "Stimme A", exact: true }),
    ).toBeVisible();
    await expect(page.getByText("Wer ist das?")).toBeVisible();
    await expect(page.getByText("in 11 von 13 eingeladen")).toBeVisible();
    await expect(page.getByText("Was Stimme A gesagt hat")).toBeVisible();
    // Consent is the person's: never ticked for them.
    const consent = page.getByRole("checkbox");
    await expect(consent).not.toBeChecked();
    await shot(page, "sprecher-stimme-a");

    await page.getByRole("button", { name: "Abspielen" }).first().click();
    const clip = await args(page, "speaker_clip");
    expect(clip[0]).toMatchObject({
      id: "m1",
      speaker: "Speaker 2",
      startS: 312,
    });

    await page.getByRole("button", { name: "Benennen" }).click();
    const named = await args(page, "name_voice");
    expect(named[0].name).toBe("Mara Keller");
    expect(named[0].emails).toEqual(["mara@example.com"]);
    expect(named[0].consent).toBe(false);
    expect(named[0].members).toHaveLength(13);
  });

  test("a named voice: emails, and naming the meetings it's still missing in", async ({
    page,
  }) => {
    await open(page, { lang: "de", theme: "dark", section: "speakers" });
    await page.getByRole("button", { name: /Jonas Weber/ }).click();
    await expect(page.getByText("In 2 Meetings noch „Speaker“")).toBeVisible();
    await page.getByRole("button", { name: "Überall benennen" }).click();
    const named = await args(page, "name_voice");
    expect(named[0].name).toBe("Jonas Weber");

    // The list shows each person's address (Robin, 27 Nov: "I still
    // don't see email addresses in the speakers").
    await expect(
      page
        .getByRole("button", { name: /Lea Brandt/ })
        .getByText(/lea@example\.com/),
    ).toBeVisible();
    await shot(page, "sprecher-liste-adressen");
    await page.getByRole("button", { name: /Lea Brandt/ }).click();
    await expect(
      page.getByText("Sokki erkennt diese Stimme wieder."),
    ).toBeVisible();
    const field = page.getByPlaceholder(
      "lea@example.com, lea.privat@example.com",
    );
    await field.fill("lea@example.com, Lea.Privat@example.com");
    await field.blur();
    const set = await args(page, "set_person_emails");
    expect(set.at(-1)).toEqual({
      name: "Lea Brandt",
      emails: ["lea@example.com", "lea.privat@example.com"],
    });
    await shot(page, "sprecher-lea");
  });

  test("mail summaries toggle works on Sprecher page and stays in sync with meeting speaker popover", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "speakers",
      emails: { "Lea Brandt": ["lea@example.com"] },
      m1: { speakers: ["Du", "Lea Brandt", "Jonas Weber"] },
    });
    await page.getByRole("button", { name: /Lea Brandt/ }).click();
    const box = page.getByRole("checkbox", {
      name: "Bekommt Meeting-Summaries per Mail",
    });
    await expect(box).toBeChecked();
    await box.uncheck();
    await expect(box).not.toBeChecked();
    expect((await args(page, "set_person_mail_opt_out")).at(-1)).toEqual({
      name: "Lea Brandt",
      noMail: true,
    });

    // Switch to Meetings, open m1, check Lea Brandt chip + popover.
    await page
      .getByRole("navigation", { name: "Sections" })
      .getByRole("button", { name: "Meetings", exact: true })
      .click();
    await page.getByText("Wochenplanung Produkt").first().click();
    const chip = page.getByRole("button", { name: "Lea Brandt", exact: true });
    await expect(chip).toHaveAttribute(
      "title",
      "Bekommt keine Notizen (deaktiviert)",
    );
    await chip.click();
    // Mail is the person's: in "Sprecher bearbeiten" (design B).
    await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
    const dialog = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
    const popBox = dialog.getByRole("checkbox", {
      name: "Bekommt die Zusammenfassung per Mail",
    });
    await expect(popBox).not.toBeChecked();
    await shot(page, "sprecher-popover-no-mail");

    // Re-enable in the meeting popover and verify Sprecher page is in sync.
    await popBox.check();
    await expect(popBox).toBeChecked();
    expect((await args(page, "set_person_mail_opt_out")).at(-1)).toEqual({
      name: "Lea Brandt",
      noMail: false,
    });
    await page.keyboard.press("Escape");
    await expect(chip).toHaveAttribute(
      "title",
      "Bekommt die Notizen an lea@example.com",
    );

    // "Alle Personen" at the card's foot: Einstellungen › Personen with Lea
    // shown, breadcrumbs back to the meeting (Robin 2026-12-08).
    await chip.click();
    await page
      .getByRole("dialog", { name: "Lea Brandt" })
      .getByRole("button", { name: "Alle Personen" })
      .click();
    await expect(page.locator("[data-section]")).toHaveAttribute(
      "data-section",
      "settings",
    );
    await expect(
      page.getByRole("heading", { name: "Lea Brandt", exact: true }),
    ).toBeVisible();
    await expect(page.locator("[data-crumbs]")).toHaveText(
      /Wochenplanung Produkt.*Personen/,
    );
    await expect(
      page.getByRole("checkbox", {
        name: "Bekommt Meeting-Summaries per Mail",
      }),
    ).toBeChecked();
    await shot(page, "personen-aus-karte");
    // The first crumb goes back to the meeting.
    await page
      .locator("[data-crumbs]")
      .getByRole("button", { name: "Wochenplanung Produkt" })
      .click();
    await expect(page.locator("[data-section]")).toHaveAttribute(
      "data-section",
      "meetings",
    );
  });

  test("English", async ({ page }) => {
    await open(page, { lang: "en", theme: "dark", section: "speakers" });
    await expect(
      page.getByRole("heading", { name: "Voice A", exact: true }),
    ).toBeVisible();
    await shot(page, "speakers-en");
  });
});

test.describe("meeting settings", () => {
  test("names from the call: a switch that says Meet shows captions", async ({
    page,
  }) => {
    await open(page, { lang: "de", theme: "dark", section: "meetings" });
    await page.getByRole("button", { name: "Meeting-Einstellungen" }).click();
    const label = page.getByText("Namen aus dem Call", { exact: true });
    await label.scrollIntoViewIfNeeded();
    await expect(label).toBeVisible();
    await expect(
      page.getByText("schaltet Sokki dafür die Untertitel ein", {
        exact: false,
      }),
    ).toBeVisible();
    await shot(page, "einstellungen-namen-aus-dem-call");
  });
});

test.describe("names in a meeting", () => {
  test("huddle of three: both names proposed, one click", async ({ page }) => {
    const now = new Date().toISOString();
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "meetings",
      extra: {
        list_meetings: [
          {
            id: "h1",
            started_at: now,
            duration_s: 18 * 60,
            status: { kind: "done" },
            tracks: ["mic.flac", "system.flac"],
            source_app: "Slack",
            title: "Launch-Plan Dezember",
            note_path: "/tmp/sokki-notes/h1.md",
            speakers: ["Du", "Speaker 2", "Speaker 3"],
            warnings: [],
            summary_missing: null,
            audio_deleted: false,
            online: true,
          },
        ],
        get_meeting_note: {
          summary: "- Speaker 2 schickt die Folien.",
          transcript:
            "[00:04] Speaker 2: Ich schick die Folien.\n[00:09] Speaker 3: Danke.",
        },
        meeting_speaker_proposals: [
          {
            speaker: "Speaker 2",
            candidates: [
              {
                name: "Lena Vogt",
                email: "lena@example.com",
                source: "invited",
              },
              {
                name: "Jonas Weber",
                email: "jonas@example.com",
                source: "invited",
              },
            ],
          },
          {
            speaker: "Speaker 3",
            candidates: [
              {
                name: "Lena Vogt",
                email: "lena@example.com",
                source: "invited",
              },
              {
                name: "Jonas Weber",
                email: "jonas@example.com",
                source: "invited",
              },
            ],
          },
        ],
      },
    });
    const chips = page.getByRole("button", { name: "Lena oder Jonas?" });
    await expect(chips).toHaveCount(2);
    await expect(
      page.getByText("Klick auf einen Sprecher", { exact: false }),
    ).toBeVisible();
    await shot(page, "huddle-vorschlag");
    await chips.first().click();
    await expect(page.getByText("Speaker 2 ist …")).toBeVisible();
    // Naming asks nothing about the voice; that comes once, at the end.
    // (The meeting's "keep this recording" switch is not about voices.)
    await expect(
      page.locator('input[type=checkbox]:not([aria-labelledby^="keep-"])'),
    ).toHaveCount(0);
    await shot(page, "huddle-auswahl");
    await page.getByRole("button", { name: /^Lena Vogt/ }).click();
    const named = await args(page, "name_voice");
    expect(named[0]).toEqual({
      members: [{ meeting_id: "h1", speaker: "Speaker 2" }],
      name: "Lena Vogt",
      emails: ["lena@example.com"],
      consent: false,
    });
    // Shown at once, before the note catches up.
    await expect(page.getByRole("button", { name: "Lena Vogt" })).toBeVisible();
  });

  test("everyone named: one question whether to keep their voices", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "meetings",
      extra: {
        list_meetings: [
          {
            id: "h2",
            started_at: new Date().toISOString(),
            duration_s: 18 * 60,
            status: { kind: "done" },
            tracks: ["mic.flac", "system.flac"],
            source_app: "Slack",
            title: "Launch-Plan Dezember",
            note_path: "/tmp/sokki-notes/h2.md",
            speakers: ["Du", "Lena Vogt", "Jonas Weber"],
            warnings: [],
            summary_missing: null,
            audio_deleted: false,
            online: true,
          },
        ],
        get_meeting_note: {
          summary: "- Lena Vogt schickt die Folien.",
          transcript:
            "[00:04] Lena Vogt: Ich schick die Folien.\n[00:09] Jonas Weber: Danke.",
        },
        meeting_voice_offer: ["Lena Vogt", "Jonas Weber"],
      },
    });
    await expect(page.getByText("Künftig von selbst erkennen?")).toBeVisible();
    const lena = page.getByRole("checkbox", { name: "Lena Vogt" });
    await expect(lena).not.toBeChecked();
    await expect(
      page.getByRole("checkbox", { name: "Jonas Weber" }),
    ).not.toBeChecked();
    const keep = page.getByRole("button", { name: "Merken" });
    await expect(keep).toBeDisabled();
    await shot(page, "huddle-am-ende");
    await lena.check();
    await keep.click();
    await expect(page.getByText("Künftig von selbst erkennen?")).toHaveCount(0);
    await expect
      .poll(async () => (await args(page, "voice_offer_done")).length)
      .toBe(1);
    const kept = await args(page, "name_voice");
    expect(kept).toEqual([
      {
        members: [{ meeting_id: "h2", speaker: "Lena Vogt" }],
        name: "Lena Vogt",
        emails: [],
        consent: true,
      },
    ]);
  });

  test('someone new: the name field, the address, "Anlegen ↩" at the bottom right', async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "meetings",
      extra: {
        list_meetings: [
          {
            id: "h3",
            started_at: new Date().toISOString(),
            duration_s: 18 * 60,
            status: { kind: "done" },
            tracks: ["mic.flac", "system.flac"],
            source_app: "Slack",
            title: "Launch-Plan Dezember",
            note_path: "/tmp/sokki-notes/h3.md",
            speakers: ["Du", "Speaker 2", "Jonas Weber"],
            warnings: [],
            summary_missing: null,
            audio_deleted: false,
            online: true,
          },
        ],
        get_meeting_note: {
          summary: "- Speaker 2 schickt die Folien bis Freitag.",
          transcript: "[00:04] Speaker 2: Ich schick die Folien bis Freitag.",
        },
        meeting_speaker_proposals: [
          {
            speaker: "Speaker 2",
            candidates: [
              {
                name: "Lena Vogt",
                email: "lena@example.com",
                source: "invited",
              },
            ],
          },
        ],
      },
    });
    const chip = page.getByRole("button", { name: "Lena?" });
    await chip.click();
    const card = page.getByRole("dialog", { name: "Speaker 2 ist …" });
    await expect(card).toBeVisible();
    // A click outside closes it; so does Esc.
    await page.getByRole("heading", { name: "Launch-Plan Dezember" }).click();
    await expect(card).toHaveCount(0);
    await chip.click();
    await page.keyboard.press("Escape");
    await expect(card).toHaveCount(0);

    await chip.click();
    // The proposal is the first row under the name field.
    await expect(card.getByRole("button", { name: /Lena Vogt/ })).toBeVisible();
    await card
      .getByRole("textbox", { name: "Name", exact: true })
      .fill("Mia Sand");
    const mail = card.getByRole("textbox", { name: "E-Mail-Adressen" });
    await mail.fill("mia@example.com");
    // The key is in the button (docs/design/shortcuts.md, Robin chose A).
    const button = card.getByRole("button", { name: /^Anlegen/ });
    await expect(button.locator("kbd")).toHaveText("↩\uFE0E");
    const [b, m, c] = await Promise.all([
      button.boundingBox(),
      mail.boundingBox(),
      card.boundingBox(),
    ]);
    // Below the last field, at the card's right edge, and the card is small.
    expect(b!.y).toBeGreaterThan(m!.y + m!.height);
    expect(Math.abs(b!.x + b!.width - (m!.x + m!.width))).toBeLessThan(2);
    expect(c!.width).toBeLessThan(320);
    await shot(page, "jemand-anderes");
    await mail.press("Enter");
    const named = await args(page, "name_voice");
    expect(named[0]).toEqual({
      members: [{ meeting_id: "h3", speaker: "Speaker 2" }],
      name: "Mia Sand",
      emails: ["mia@example.com"],
      consent: false,
    });
    await expect(card).toHaveCount(0);
  });

  test("an address typed is kept: on close, on Esc, on Enter, and shown again", async ({
    page,
  }) => {
    // Robin, 27 Nov: an address typed in the card was lost, whether he
    // clicked "Benennen" or not.
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "meetings",
      extra: {
        list_meetings: [
          {
            id: "m5",
            started_at: new Date().toISOString(),
            duration_s: 30 * 60,
            status: { kind: "done" },
            tracks: ["mic.flac", "system.flac"],
            source_app: "Zoom",
            title: "Planung Januar",
            note_path: "/tmp/sokki-notes/m5.md",
            speakers: ["Du", "Jonas Weber", "Speaker 3"],
            warnings: [],
            summary_missing: null,
            audio_deleted: false,
            online: true,
          },
        ],
        get_meeting_note: {
          summary: "- Jonas Weber bucht den Raum.",
          transcript: "[00:04] Jonas Weber: Ich buche den Raum.",
        },
      },
    });
    const chip = page.getByRole("button", { name: "Jonas Weber", exact: true });
    // Addresses are the person's: in "Sprecher bearbeiten" (design B).
    const card = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
    const edit = async () => {
      await chip.click();
      await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
    };
    const mail = (n: number) =>
      card.getByRole("textbox", { name: `E-Mail-Adresse ${n}` });

    // Typed, then a click outside: kept.
    await edit();
    await card.getByRole("button", { name: "Weitere E-Mail-Adresse" }).click();
    await mail(1).fill("jonas@example.com");
    await page.getByRole("heading", { name: "Planung Januar" }).click();
    await expect(card).toHaveCount(0);
    expect(await args(page, "set_person_emails")).toEqual([
      { name: "Jonas Weber", emails: ["jonas@example.com"] },
    ]);
    // The chip says where the notes go.
    await expect(chip).toHaveAttribute(
      "title",
      "Bekommt die Notizen an jonas@example.com",
    );
    await shot(page, "chip-mit-adresse");
    await edit();
    await expect(mail(1)).toHaveValue("jonas@example.com");

    // A second one, then Esc: kept, and nothing saved twice.
    await card.getByRole("button", { name: "Weitere E-Mail-Adresse" }).click();
    await mail(2).fill("j.weber@example.com");
    await page.keyboard.press("Escape");
    await expect(card).toHaveCount(0);
    await edit();
    await expect(mail(2)).toHaveValue("j.weber@example.com");
    // Closed without a change: nothing new is saved.
    await page.keyboard.press("Escape");
    expect(await args(page, "set_person_emails")).toHaveLength(2);

    // Enter with the name unchanged saves the address too and closes.
    await edit();
    await card
      .getByRole("button", { name: "j.weber@example.com entfernen" })
      .click();
    await mail(1).press("Enter");
    await expect(card).toHaveCount(0);
    const set = await args(page, "set_person_emails");
    expect(set[set.length - 1]).toEqual({
      name: "Jonas Weber",
      emails: ["jonas@example.com"],
    });
    // Renaming is a different thing: nothing went through name_voice.
    expect(await args(page, "name_voice")).toHaveLength(0);
  });

  test("a new name typed and the card closed: the speaker is named", async ({
    page,
  }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "meetings",
      extra: {
        list_meetings: [
          {
            id: "m6",
            started_at: new Date().toISOString(),
            duration_s: 30 * 60,
            status: { kind: "done" },
            tracks: ["mic.flac"],
            source_app: null,
            title: "Kurz abgestimmt",
            note_path: "/tmp/sokki-notes/m6.md",
            speakers: ["Du", "Speaker 2"],
            warnings: [],
            summary_missing: null,
            audio_deleted: false,
            online: false,
          },
        ],
        get_meeting_note: {
          summary: "- Speaker 2 schreibt das Protokoll.",
          transcript: "[00:04] Speaker 2: Ich schreibe das Protokoll.",
        },
      },
    });
    await page.getByRole("button", { name: "Speaker 2", exact: true }).click();
    const card = page.getByRole("dialog", { name: "Speaker 2 ist …" });
    await card
      .getByRole("textbox", { name: "Name", exact: true })
      .fill("Ida Kern");
    await card
      .getByRole("textbox", { name: "E-Mail-Adressen" })
      .fill("ida@example.com");
    await page.keyboard.press("Escape");
    await expect(card).toHaveCount(0);
    expect(await args(page, "name_voice")).toEqual([
      {
        members: [{ meeting_id: "m6", speaker: "Speaker 2" }],
        name: "Ida Kern",
        emails: ["ida@example.com"],
        consent: false,
      },
    ]);
  });

  test("chips on a second row: the card hangs under the clicked chip", async ({
    page,
  }) => {
    // Made-up names, long enough that the chips wrap.
    const people = [
      "Du",
      "Annika Brandtmüller",
      "Konstantin Oberhauser",
      "Friederike Wallenstein",
      "Maximilian Hohenberger",
      "Theresa Lichtenfeld",
      "Bartholomäus Grünwald",
      "Speaker 8",
    ];
    await open(page, {
      lang: "de",
      theme: "dark",
      section: "meetings",
      extra: {
        list_meetings: [
          {
            id: "w1",
            started_at: new Date().toISOString(),
            duration_s: 45 * 60,
            status: { kind: "done" },
            tracks: ["mic.flac", "system.flac"],
            source_app: "Zoom",
            title: "Großes Planungstreffen",
            note_path: "/tmp/sokki-notes/w1.md",
            speakers: people,
            warnings: [],
            summary_missing: null,
            audio_deleted: false,
            online: true,
          },
        ],
        get_meeting_note: {
          summary: "- Speaker 8 bucht den Raum.",
          transcript: "[00:04] Speaker 8: Ich buche den Raum.",
        },
        meeting_speaker_proposals: [
          {
            speaker: "Speaker 8",
            candidates: [
              {
                name: "Lena Vogt",
                email: "lena@example.com",
                source: "invited",
              },
            ],
          },
        ],
      },
    });
    const first = page.getByRole("button", { name: "Du", exact: true });
    const chip = page.getByRole("button", { name: "Lena?" });
    const [f, c0] = await Promise.all([
      first.boundingBox(),
      chip.boundingBox(),
    ]);
    // The test only means something when the chip really sits lower.
    expect(c0!.y).toBeGreaterThan(f!.y + f!.height);

    await chip.click();
    const card = page.getByRole("dialog", { name: "Speaker 8 ist …" });
    await expect(card).toBeVisible();
    const arrow = card.locator("span[aria-hidden=true]").first();
    const [c, k, a] = await Promise.all([
      chip.boundingBox(),
      card.boundingBox(),
      arrow.boundingBox(),
    ]);
    // Below the chip, not over it; the arrow points at this chip.
    expect(k!.y).toBeGreaterThanOrEqual(c!.y + c!.height);
    expect(k!.y - (c!.y + c!.height)).toBeLessThan(14);
    const tip = a!.x + a!.width / 2;
    expect(tip).toBeGreaterThan(c!.x);
    expect(tip).toBeLessThan(c!.x + c!.width);
    // And it stays inside the window.
    const width = page.viewportSize()!.width;
    expect(k!.x).toBeGreaterThanOrEqual(0);
    expect(k!.x + k!.width).toBeLessThanOrEqual(width);
    await shot(page, "zweite-reihe");
  });
});
