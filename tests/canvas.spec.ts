import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * Whole pages for the design canvas's page "Sokki heute" that no other
 * spec photographs. `scripts/canvas-shots.sh` runs every spec and gathers
 * one picture per board (see `docs/canvas-boards.json`), so the canvas
 * shows the app as it is built, not as it was drawn.
 *
 * Each picture is named after its board. A tall page is photographed at
 * its full height. Everything shown is the fake app's invented data.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/canvas";

/** Grows the window to the tallest scrolling area, so nothing is cut. */
async function fullHeight(page: Page) {
  const extra = await page.evaluate(() => {
    let more = 0;
    for (const el of Array.from(document.querySelectorAll<HTMLElement>("*"))) {
      const s = getComputedStyle(el);
      if (!/(auto|scroll)/.test(s.overflowY)) continue;
      more = Math.max(more, el.scrollHeight - el.clientHeight);
    }
    return more;
  });
  if (extra > 0) {
    const size = page.viewportSize()!;
    await page.setViewportSize({
      width: size.width,
      height: Math.min(size.height + extra, 4000),
    });
  }
}

async function board(page: Page, name: string, tall = false) {
  if (tall) await fullHeight(page);
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const de: Scenario = { lang: "de", theme: "dark" };

test.use({ viewport: { width: 1120, height: 720 } });

test("Einstellungen, whole page", async ({ page }) => {
  await open(page, { ...de, section: "settings" });
  await expect(
    page.getByRole("heading", { level: 1, name: "Einstellungen" }),
  ).toBeVisible();
  await board(page, "S-Einstellungen", true);
});

test("Meeting-Einstellungen, whole page", async ({ page }) => {
  await open(page, { ...de, section: "meetings" });
  await page.getByRole("button", { name: "Meeting-Einstellungen" }).click();
  await page.waitForTimeout(400);
  await board(page, "S-Meeting-Einstellungen", true);
});

/** A few speech models as the Modelle page lists them. */
function model(
  id: string,
  name: string,
  description: string,
  size_mb: number,
  is_downloaded: boolean,
  is_recommended = false,
) {
  return {
    id,
    name,
    description,
    filename: `${id}.gguf`,
    source: "Local",
    size_mb,
    is_downloaded,
    is_downloading: false,
    partial_size: 0,
    accuracy_score: 0.8,
    speed_score: 0.8,
    supports_translation: false,
    is_recommended,
    supported_languages: ["de", "en"],
    supports_language_selection: true,
    is_custom: false,
    supports_streaming: true,
    supports_language_detection: true,
  };
}

test("Modelle", async ({ page }) => {
  await open(page, {
    ...de,
    section: "models",
    extra: {
      get_available_models: [
        model(
          "parakeet-tdt-0.6b-v3",
          "Parakeet V3",
          "Schnell und genau, 25 Sprachen.",
          478,
          true,
          true,
        ),
        model(
          "whisper-large-v3-turbo",
          "Whisper Turbo",
          "Viele Sprachen, etwas langsamer.",
          1600,
          false,
        ),
        model(
          "whisper-small",
          "Whisper Small",
          "Klein, für ältere Macs.",
          487,
          false,
        ),
        model(
          "moonshine-base",
          "Moonshine Base",
          "Sehr klein, nur Englisch.",
          58,
          false,
        ),
      ],
    },
  });
  await page.waitForTimeout(400);
  await board(page, "S-Modelle");
});

test("Personen: from a person's card to Einstellungen › Personen", async ({
  page,
}) => {
  // Leiste 1 (Robin 2026-12-08): "Alle Personen" at the card's foot.
  await open(page, {
    ...de,
    section: "meetings",
    emails: { "Lea Brandt": ["lea@example.com"] },
    m1: { speakers: ["Du", "Lea Brandt", "Jonas Weber"] },
  });
  await page.getByText("Wochenplanung Produkt").first().click();
  await page.getByRole("button", { name: "Lea Brandt", exact: true }).click();
  await page.waitForTimeout(400);
  await board(page, "S-Sprecher-Karte");
  await page.getByRole("button", { name: "Alle Personen" }).click();
  await page.waitForTimeout(400);
  await board(page, "S-Sprecher");
});

test("Diktate", async ({ page }) => {
  await open(page, { ...de, section: "history" });
  await page.waitForTimeout(400);
  await board(page, "S-Diktate-Liste");
});

test("Wörterbuch, whole page", async ({ page }) => {
  await open(page, { ...de, section: "vocabulary" });
  await page.waitForTimeout(400);
  await board(page, "S-Woerterbuch-Ganz", true);
});

test("Wörterbuch, learned and heard-as words", async ({ page }) => {
  await open(page, {
    ...de,
    section: "vocabulary",
    // Made-up words, as Sokki would learn them from typing and dictation.
    learned: ["Quorbit", "Feldmoos", "Tarnlicht", "Wimbelkraut"],
    heardAs: [
      { heard: "Kwor bit", word: "Quorbit" },
      { heard: "Feld Moos", word: "Feldmoos" },
      { heard: "Wimmel Kraut", word: "Wimbelkraut" },
    ],
  });
  await expect(page.getByText("Gelernt aus deinem Schreiben")).toBeVisible();
  await expect(page.getByText("Gehört als")).toBeVisible();
  await expect(page.getByText("Kwor bit")).toBeVisible();
  await page.waitForTimeout(400);
  await board(page, "S-Woerterbuch-Gelernt", true);
});

test("Notizen, a meeting open", async ({ page }) => {
  await open(page, { ...de, section: "meetings" });
  await page.getByText("Wochenplanung Produkt").first().click();
  await page.waitForTimeout(400);
  await board(page, "C1-Lesebereich");
});

test("title right after the stop", async ({ page }) => {
  await open(page, {
    ...de,
    section: "meetings",
    m1: {
      title: null,
      source_app: "Google Meet",
      status: { kind: "processing", stage: "summarizing", progress: null },
    },
  });
  await page.getByText("Google Meet").first().click();
  await page.waitForTimeout(400);
  await board(page, "F5-Titel");
});

test("the menu at the start button", async ({ page }) => {
  await open(page, { ...de, section: "meetings" });
  await page.getByRole("button", { name: "Weitere Aufnahmen" }).click();
  await expect(page.getByRole("menuitem").first()).toBeVisible();
  await board(page, "Meeting-mit-Bildschirm");
});

test("after naming everyone: recognise them from now on?", async ({ page }) => {
  await open(page, {
    ...de,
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
  await board(page, "S-Sprecher-merken");
});

test("Modelle › Sprachmodell", async ({ page }) => {
  await open(page, { ...de, section: "models" });
  await page.getByRole("tab", { name: "Sprachmodell" }).click();
  await page.waitForTimeout(500);
  await board(page, "S-Sprachmodell", true);
});
