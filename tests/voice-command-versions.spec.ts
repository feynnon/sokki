import { test } from "@playwright/test";
import { open } from "./fake-app";

// "Sag's Sokki" voice commands (design exploration, not a regression test): the real
// overlay as the app draws it today, with an invented command. The four versions on the
// design canvas (page "Offen · Sag's Sokki") place these shots on a drawn Mac screen and
// add only what each version is about. docs/research/vegaflow-2026-12.md
// Runs only with DESIGN=1: DESIGN=1 bunx playwright test tests/voice-command-versions.spec.ts
const OUT = process.env.SHOT_DIR ?? "test-results/voice-command-versions";

const SAID = "Öffne YouTube und such nach Regengeräuschen";
const STEPS =
  "✓ Safari geöffnet\n✓ youtube.com geladen\n→ Sucht „Regengeräusche“ …";

test.skip(!process.env.DESIGN, "design screenshots only with DESIGN=1");

for (const [name, size, text, panel] of [
  ["befehl-pille", { width: 400, height: 120 }, SAID, false],
  ["befehl-panel", { width: 400, height: 184 }, STEPS, true],
] as const) {
  test(name, async ({ page }) => {
    await open(page, {
      lang: "de",
      theme: "dark",
      path: "/src/overlay/index.html",
    });
    await page.setViewportSize(size);
    await page.evaluate(() =>
      (window as any).__emit("show-overlay", "streaming"),
    );
    await page.evaluate(
      ([t, p]) =>
        (window as any).__emit("stream-text-event", {
          cleaned: p ? t : "",
          committed: p ? "" : t,
          tentative: "",
          cleanup: p,
        }),
      [text, panel] as const,
    );
    await page.evaluate(() =>
      (window as any).__emit("stream-phase-event", {
        phase: "working",
        kind: "polishing",
      }),
    );
    await page.waitForTimeout(700);
    await page.screenshot({ path: `${OUT}/${name}.png`, omitBackground: true });
  });
}
