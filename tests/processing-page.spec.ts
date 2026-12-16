import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * A meeting still being processed is a usable page (Robin, 2026-12-15;
 * design B, 2026-12-16): two columns as while recording, own notes right
 * away, the transcript as soon as there is one, the summary's state above
 * the notes, and "send / don't send" can be said before the summary
 * exists. Once done: the known reader with its tabs. Fake app, invented
 * meeting and names.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/processing-page";

const to = [
  { name: "Lea Brandt", email: "lea@example.com" },
  { name: "Jonas Weber", email: "jonas@example.com" },
];

const preview = {
  event: "Wochenplanung Produkt",
  to,
  skipped: [],
  subject: null,
  body: null,
  problem: null,
  mailed: null,
  sending: false,
  in_person: false,
};

const processing = (stage: string, extra: Record<string, unknown> = {}) => ({
  status: { kind: "processing", stage, progress: null },
  note_path: null,
  speakers: [],
  title: "Wochenplanung Produkt",
  ...extra,
});

async function called(page: Page, cmd: string) {
  return page.evaluate(
    (c) => ((window as any).__args as [string, any][]).filter(([n]) => n === c),
    cmd,
  );
}

/** Changes the first meeting the way the app's next event would. */
async function update(page: Page, patch: Record<string, unknown>) {
  await page.evaluate(async (p) => {
    const w = window as any;
    const list = await w.__TAURI_INTERNALS__.invoke("list_meetings", {});
    const m = list.map((r: any) => (r.id === "m1" ? { ...r, ...p } : r));
    w.__override = { ...(w.__override ?? {}), list_meetings: m };
    w.__emit("meeting-changed", { id: "m1" });
  }, patch);
}

test("while processing: two columns, notes at once, the transcript right", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: processing("transcribing"),
    extra: {
      meeting_early_transcript: {
        text: "[03:10] Für den Herbst haben wir viertausend Euro.\n[09:38] Die Druckerei braucht die Dateien bis Freitag.",
        final: false,
      },
      meeting_mail_preview: preview,
    },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByText("Wochenplanung Produkt").first().click();

  // As while recording: the notes field left, no tabs yet.
  const notes = page.getByRole("textbox", { name: "Deine Notizen" });
  await expect(notes).toBeVisible();
  await expect(page.getByRole("tab", { name: "Notizen" })).toHaveCount(0);
  // The state of the summary, once, above the notes.
  await expect(page.locator("[data-summary-pending]")).toHaveCount(1);
  await expect(page.getByText("Wird transkribiert…")).toBeVisible();
  await expect(
    page.getByText("Deine Notizen kommen etwa 3 Minuten nach dem Auflegen."),
  ).toBeVisible();
  await notes.click();
  await notes.pressSequentially("Budget?");
  await expect
    .poll(() =>
      page.evaluate(() => (window as any).__notes?.m1 as string | undefined),
    )
    .toBe("Budget?");
  await expect(
    page.getByText(
      "Notizen gehen nach der Zusammenfassung an Lea Brandt, Jonas Weber",
    ),
  ).toBeVisible();

  // Right: the live text first, marked provisional.
  const right = page.locator("[data-early-column]");
  await expect(right).toHaveAttribute("data-early-column", "live");
  await expect(right.getByText(/Live-Text, vorläufig/)).toBeVisible();
  await expect(
    right.getByText("Die Druckerei braucht die Dateien bis Freitag."),
  ).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/notes-de.png` });

  // The real transcript arrives: speakers now, the live note goes.
  await page.evaluate(() => {
    const w = window as any;
    w.__override = {
      meeting_early_transcript: {
        text: "[03:10] Speaker 1: Für den Herbst haben wir viertausend Euro.\n[09:38] Speaker 2: Die Druckerei braucht die Dateien bis Freitag.",
        final: true,
      },
    };
  });
  await update(page, processing("summarizing"));
  await expect(right).toHaveAttribute("data-early-column", "final");
  await expect(
    right.getByText(/Die Sprecher kannst du benennen/),
  ).toBeVisible();
  await expect(right.getByText("Speaker 2:")).toBeVisible();
  await expect(
    page.getByText("Zusammenfassung wird geschrieben…"),
  ).toBeVisible();
  // The notes typed so far stay in the field.
  await expect(notes).toHaveValue("Budget?");
  await page.screenshot({ path: `${SHOTS}/transcript-de.png` });
});

test("send or don't, said while processing", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: processing("summarizing"),
    extra: { meeting_mail_preview: preview, meeting_mail_hold: null },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByText("Wochenplanung Produkt").first().click();
  const line = page.locator("[data-mail-choice]");
  await expect(line).toHaveAttribute("data-mail-choice", "send");
  await line.getByRole("button", { name: "Nicht senden" }).click();
  // At once, before the record answers.
  await expect(line).toHaveAttribute("data-mail-choice", "hold");
  await expect(line).toContainText("Notizen gehen an niemanden");
  expect(await called(page, "meeting_mail_hold")).toHaveLength(1);
  await page.screenshot({ path: `${SHOTS}/held-de.png` });
  await update(page, { mail_held: true });
  await line.getByRole("button", { name: "Doch senden" }).click();
  await expect(line).toHaveAttribute("data-mail-choice", "send");
  expect(await called(page, "meeting_mail_send_later")).toHaveLength(1);
});

test("automatic sending off: asks, and 'Senden' plans it", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: processing("summarizing"),
    meetingSettings: { mail_notes_auto: false },
    extra: { meeting_mail_preview: preview },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByText("Wochenplanung Produkt").first().click();
  const line = page.locator("[data-mail-choice]");
  await expect(line).toContainText(
    "Notizen danach an Lea Brandt, Jonas Weber senden?",
  );
  await line.getByRole("button", { name: "Senden", exact: true }).click();
  await expect(line).toHaveAttribute("data-mail-choice", "send");
  expect(await called(page, "meeting_mail_send_later")).toHaveLength(1);
});

test("done: the known reader with its tabs, the typed notes kept", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: processing("summarizing"),
    extra: { meeting_mail_preview: preview },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByText("Wochenplanung Produkt").first().click();
  const notes = page.getByRole("textbox", { name: "Deine Notizen" });
  await notes.click();
  await notes.pressSequentially("Budget?\nDruckerei bis Fr");
  await expect
    .poll(() => page.evaluate(() => (window as any).__notes?.m1))
    .toBe("Budget?\nDruckerei bis Fr");

  await page.evaluate(() => {
    (window as any).__override = {
      get_meeting_note: {
        summary:
          "## Zusammenfassung\n\n- Die Herbstaktion startet am 6. Oktober.",
        transcript: "[03:10] Lea: Für den Herbst haben wir viertausend Euro.",
        combined: "- Budget?\n  - 4.000 € gesamt\n- Druckerei bis Fr",
        cites: [],
      },
    };
  });
  await update(page, {
    status: { kind: "done" },
    note_path: "/tmp/sokki-notes/m1.md",
    speakers: ["Du", "Lea", "Jonas"],
  });
  // The finished page as always: tabs, Kombiniert first (notes typed).
  await expect(page.locator("[data-early-column]")).toHaveCount(0);
  await expect(page.locator("[data-summary-pending]")).toHaveCount(0);
  await expect(page.getByRole("tab", { name: "Kombiniert" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByText("4.000 € gesamt")).toBeVisible();
  await page.screenshot({ path: `${SHOTS}/done-de.png` });
  await page.getByRole("tab", { name: "Notizen" }).click();
  await expect(notes).toHaveValue("Budget?\nDruckerei bis Fr");
  await page.getByRole("tab", { name: /AI-Zusammenfassung/ }).click();
  await expect(
    page.getByText("Die Herbstaktion startet am 6. Oktober."),
  ).toBeVisible();
  await expect(page.locator("[data-mail-choice]")).toHaveCount(0);
});

test("a summary tried again later keeps the finished page", async ({
  page,
}) => {
  // The note is there; only its summary is written again (after a failed
  // try, every 10 s by itself).
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    m1: processing("summarizing", { note_path: "/tmp/sokki-notes/m1.md" }),
    extra: {
      meeting_mail_preview: preview,
      get_meeting_note: {
        summary: "",
        transcript: "[03:10] Lea: Für den Herbst haben wir viertausend Euro.",
        combined: "",
        cites: [],
      },
    },
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByText("Wochenplanung Produkt").first().click();
  await expect(page.getByRole("tab", { name: "Transkript" })).toBeVisible();
  await expect(page.locator("[data-early-column]")).toHaveCount(0);
  // No send choice of the processing page on a finished note.
  await expect(page.locator("[data-mail-choice]")).toHaveCount(0);
});
