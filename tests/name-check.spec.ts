import { test, expect, type Page } from "@playwright/test";
import { open } from "./fake-app";

/**
 * Names check (design A3, Robin 18.12.2026): the summary's model corrected
 * misheard names by itself; under the summary each chip says
 * "heard → name" with "Rückgängig", a taken-back chip is struck through
 * with "Wiederherstellen". The switch sits under Claude Code in Modelle ›
 * Sprachmodell. Fake app, made-up names.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/name-check";

const summary =
  "## Zusammenfassung\n\n**TL;DR:** Lea testet Brightlane und bucht die Termine über Calendly.\n\n- Lea testet Brightlane bis Freitag.\n- Termine laufen über Calendly.";

const fix = (heard: string, name: string, searched: boolean) => ({
  heard,
  name,
  kind: "product",
  searched,
  transcript: 1,
  at: [0],
  undone: false,
  learned: "exact",
  word_added: true,
});

const record = {
  id: "w1",
  started_at: new Date().toISOString(),
  duration_s: 34 * 60,
  status: { kind: "done" },
  tracks: ["mic.flac", "system.flac"],
  source_app: "Zoom",
  title: "Wochenplanung Produkt",
  note_path: "/tmp/sokki-notes/w1.md",
  speakers: ["Du", "Lea"],
  warnings: [],
  summary_missing: null,
  audio_deleted: false,
  online: true,
  summary_model: "claude_cli|sonnet",
  name_fixes: [
    fix("bright lane", "Brightlane", true),
    fix("calendarly", "Calendly", false),
  ],
};

async function meeting(page: Page) {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "meetings",
    meetingSettings: {
      summary_enabled: true,
      llm_provider: "claude_cli",
      cli_model: "sonnet",
    },
    extra: {
      list_meetings: [record],
      get_meeting_note: {
        summary,
        transcript: "[00:00] Lea: Ich teste Brightlane.",
        combined: "",
        cites: [],
      },
      find_llm_clis: [
        { provider: "claude_cli", path: "/x/claude", logged_in: true },
      ],
    },
  });
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.getByRole("tab", { name: "AI-Zusammenfassung" }).click();
  await page.locator("[data-name-fixes]").waitFor();
}

test("each corrected name says heard → name, one click takes it back", async ({
  page,
}) => {
  await meeting(page);
  const bar = page.locator("[data-name-fixes]");
  await expect(
    bar.getByText("Namen automatisch korrigiert, auch im Transkript"),
  ).toBeVisible();
  const chip = bar.locator('[data-name-fix="Calendly"]');
  await expect(chip).toHaveText(/calendarly\s*→\s*Calendly\s*Rückgängig/);
  // Looked up on the web: says so on hover.
  await expect(bar.locator('[data-name-fix="Brightlane"]')).toHaveAttribute(
    "title",
    "Im Web nachgeschlagen",
  );
  await page.screenshot({ path: `${SHOTS}/1-korrigiert.png` });

  await chip.getByRole("button", { name: "Rückgängig" }).click();
  await expect(chip).toHaveAttribute("data-undone", "true");
  await expect(chip.getByRole("button")).toHaveText("Wiederherstellen");
  await expect(bar.locator('[data-name-fix="Brightlane"]')).not.toHaveAttribute(
    "data-undone",
    "true",
  );
  await page.screenshot({ path: `${SHOTS}/2-rueckgaengig.png` });

  await chip.getByRole("button", { name: "Wiederherstellen" }).click();
  await expect(chip).not.toHaveAttribute("data-undone", "true");

  await bar.getByRole("button", { name: "Alle rückgängig" }).click();
  await expect(bar.locator("[data-undone=true]")).toHaveCount(2);
  await expect(
    bar.getByRole("button", { name: "Alle wiederherstellen" }),
  ).toBeVisible();
});

test("the switch sits under Claude Code, on by default", async ({ page }) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "models",
    meetingSettings: {
      summary_enabled: true,
      llm_provider: "claude_cli",
      cli_model: "sonnet",
    },
    extra: {
      find_llm_clis: [
        { provider: "claude_cli", path: "/x/claude", logged_in: true },
      ],
      meeting_llm_status: { state: "ready", detail: "sonnet" },
    },
  });
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.getByRole("tab", { name: "Sprachmodell" }).click();
  const sw = page.locator("[data-name-check-switch]");
  await expect(sw.getByText("Namen im Web prüfen")).toBeVisible();
  await expect(
    sw.getByText(/schlägt Claude Code .* Websuche von Anthropic/),
  ).toBeVisible();
  await expect(sw.getByRole("checkbox")).toBeChecked();
  await page.screenshot({ path: `${SHOTS}/3-schalter.png` });
  await sw.getByRole("checkbox").uncheck({ force: true });
  await expect(sw.getByRole("checkbox")).not.toBeChecked();
});

test("the Wörterbuch says where a learned name came from, hints marked", async ({
  page,
}) => {
  await open(page, {
    lang: "de",
    theme: "dark",
    section: "vocabulary",
    glossary: ["Sokki", "Calendly"],
    heardAs: [
      {
        heard: "calendarly",
        word: "Calendly",
        source: "name_check",
        meeting: "Wochenplanung Produkt",
      },
      {
        heard: "lantern",
        word: "Lanternly",
        source: "name_hint",
        meeting: "Wochenplanung Produkt",
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 860 });
  const sec = page
    .locator("section")
    .filter({ has: page.getByRole("heading", { name: "Gehört als" }) });
  await expect(sec.getByText("· Wochenplanung Produkt")).toHaveCount(2);
  await expect(sec.getByText("nur Hinweis")).toHaveCount(1);
  await page.screenshot({ path: `${SHOTS}/4-woerterbuch.png`, fullPage: true });
});

test("when the note can't be changed, the chip goes back and says so", async ({
  page,
}) => {
  await meeting(page);
  await page.evaluate(() => {
    (window as unknown as { __fail: Record<string, string> }).__fail = {
      set_name_fix_undone: "No note",
    };
  });
  const bar = page.locator("[data-name-fixes]");
  const chip = bar.locator('[data-name-fix="Calendly"]');
  await chip.getByRole("button", { name: "Rückgängig" }).click();
  await expect(bar.getByRole("alert")).toHaveText(
    "Die Notiz ließ sich nicht ändern. Versuch es noch einmal.",
  );
  await expect(chip).not.toHaveAttribute("data-undone", "true");
});
