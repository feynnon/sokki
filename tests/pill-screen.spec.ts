import { test, expect } from "@playwright/test";
import { open } from "./fake-app";

/**
 * The recording pill's screen button (Robin's pick A, 7.12.2026): adds the
 * screen to a meeting that already records, or takes it out again. Without
 * Screen Recording allowed the pill says it comes only after the meeting
 * (nothing is asked mid-meeting: allowing it restarts Sokki). Fake app,
 * invented meeting.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/pill-screen";

const pill = (page: import("@playwright/test").Page) =>
  open(page, {
    lang: "de",
    theme: "dark",
    recording: true,
    path: "/src/meeting-indicator/index.html",
  });

test("the screen button sits left of stop and adds the screen", async ({
  page,
}) => {
  await pill(page);
  const add = page.getByRole("button", { name: "Bildschirm dazunehmen" });
  await expect(add).toBeVisible();
  await expect(add).toHaveAttribute("aria-pressed", "false");
  // Left of stop, in the pill.
  const a = (await add.boundingBox())!;
  const stop = (await page
    .getByRole("button", { name: "Aufnahme beenden" })
    .boundingBox())!;
  expect(a.x + a.width).toBeLessThan(stop.x);
  expect(a.width).toBe(28);
  expect(stop.x - (a.x + a.width)).toBe(12);

  // Rust sends hover (a background app's page gets none of its own).
  await page.evaluate(() =>
    (window as any).__emit("meeting-indicator-hover-screen", true),
  );
  await expect(page.locator(".tip")).toHaveText("Bildschirm dazunehmen");
  await page.screenshot({
    path: `${SHOTS}/1-hover.png`,
    animations: "disabled",
  });
  await page.evaluate(() =>
    (window as any).__emit("meeting-indicator-hover-screen", false),
  );

  await add.click();
  const on = page.getByRole("button", { name: "Bildschirm wird aufgenommen" });
  await expect(on).toHaveAttribute("aria-pressed", "true");
  await expect(on).toHaveClass(/is-on/);
  await page.screenshot({ path: `${SHOTS}/2-on.png`, animations: "disabled" });
  const calls: string[] = await page.evaluate(() => (window as any).__calls);
  expect(calls).toContain("toggle_meeting_screen");
  expect(calls).not.toContain("stop_meeting_recording");
  expect(calls).not.toContain("open_meeting_from_pill");

  // A second press takes it out again.
  await on.click();
  await expect(add).toHaveAttribute("aria-pressed", "false");
});

test("the app says when the screen joined or failed (meeting-screen)", async ({
  page,
}) => {
  await pill(page);
  await page.evaluate(() => (window as any).__emit("meeting-screen", true));
  await expect(
    page.getByRole("button", { name: "Bildschirm wird aufgenommen" }),
  ).toBeVisible();
  // The capture didn't start: back to out.
  await page.evaluate(() => (window as any).__emit("meeting-screen", false));
  await expect(
    page.getByRole("button", { name: "Bildschirm dazunehmen" }),
  ).toBeVisible();
});

test("not allowed: the pill points to the Sokki window", async ({ page }) => {
  await pill(page);
  // The command fails the way Rust does without Screen Recording.
  await page.evaluate(() => {
    const w = window as any;
    const invoke = w.__TAURI_INTERNALS__.invoke;
    w.__TAURI_INTERNALS__.invoke = async (cmd: string, args: unknown) => {
      if (cmd === "toggle_meeting_screen") {
        w.__calls.push(cmd);
        throw "screen_not_allowed";
      }
      return invoke(cmd, args);
    };
  });
  await page.getByRole("button", { name: "Bildschirm dazunehmen" }).click();
  const note = page.getByRole("status");
  await expect(note).toHaveText("Im Sokki-Fenster erlauben");
  await expect(
    page.getByRole("button", { name: "Bildschirm dazunehmen" }),
  ).toHaveAttribute("aria-pressed", "false");
  // The tooltip wraps to the pill's width; the window is as wide.
  const n = (await note.boundingBox())!;
  const p = (await page.locator(".pill").boundingBox())!;
  expect(n.width).toBeLessThanOrEqual(p.width + 1);
  await page.screenshot({
    path: `${SHOTS}/3-not-allowed.png`,
    animations: "disabled",
  });
  // Gone after 4 s.
  await expect(note).toBeHidden({ timeout: 6000 });
});

test("macOS's picker: the pill asks, then says what is recorded", async ({
  page,
}) => {
  // Robin's pick 2, 10.12.2026: every start with the screen opens macOS's
  // picker; the pill shows it is open, then what was chosen.
  await pill(page);
  await page.evaluate(() => {
    const w = window as any;
    w.__emit("meeting-screen", true);
    w.__emit("meeting-screen-choice", {
      picking: true,
      kind: null,
      name: null,
    });
  });
  const choice = page.getByTestId("pill-screen-choice");
  await expect(choice).toHaveText("Wähle, was aufgenommen wird …");
  await page.screenshot({
    path: `${SHOTS}/4-picking.png`,
    animations: "disabled",
  });
  await page.evaluate(() =>
    (window as any).__emit("meeting-screen-choice", {
      picking: false,
      kind: "window",
      name: "Zoom",
    }),
  );
  await expect(choice).toHaveText("Zoom-Fenster");
  await page.screenshot({
    path: `${SHOTS}/5-chosen.png`,
    animations: "disabled",
  });
  // The pill is as wide as its content: the stop button stays inside.
  const p = (await page.locator(".pill").boundingBox())!;
  const stop = (await page
    .getByRole("button", { name: "Aufnahme beenden" })
    .boundingBox())!;
  expect(stop.x + stop.width).toBeLessThanOrEqual(p.x + p.width);
  // The picker closed: no screen, no words.
  await page.evaluate(() => {
    const w = window as any;
    w.__emit("meeting-screen-choice", {
      picking: false,
      kind: null,
      name: null,
    });
    w.__emit("meeting-screen", false);
  });
  await expect(choice).toBeHidden();
});
