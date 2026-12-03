// sokki.org/copy, the page the notes mail's "copy" buttons open
// (website/copy/, crates/meeting-mail/src/copy_link.rs). Served from the
// website folder under its real address, offline: every request is
// answered here, so the test also sees everything the page asks for.
import {
  test,
  expect,
  webkit,
  type Page,
  type BrowserContext,
} from "@playwright/test";
import { gzipSync } from "node:zlib";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SITE = path.join(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
  "website",
);

// Made by the Rust side (`cargo run --example mail -- copy-link s de …`),
// so the page reads exactly what the mail writes.
const RUST_LINK =
  "https://sokki.org/copy/#1.s.de.H4sIAAAAAAAC_wGQAG__V29jaGVucGxhbnVuZyBOb3JkbGljaHQKClp1c2FtbWVuZmFzc3VuZwoKRGVyIExhdW5jaCByw7xja3QgYXVmIGRlbiA4LiBEZXplbWJlci4g4oCeR3V04oCcIOKAkyAxMi4wMDAg4oKsIPCfjokKCkF1ZmdhYmVuCgrigKIgTWlyYTogU2NyZWVuc2hvdHMKGHvLS5AAAAA";
const RUST_TEXT =
  "Wochenplanung Nordlicht\n\nZusammenfassung\n\nDer Launch rückt auf den 8. Dezember. „Gut“ – 12.000 € 🎉\n\nAufgaben\n\n• Mira: Screenshots\n";

function link(kind: "s" | "t", lang: string, text: string) {
  const data = gzipSync(Buffer.from(text, "utf8")).toString("base64url");
  return `https://sokki.org/copy/#1.${kind}.${lang}.${data}`;
}

const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
};

/** Serves sokki.org from the website folder; returns every URL asked for. */
async function serve(context: BrowserContext) {
  const asked: string[] = [];
  await context.route("**/*", (route) => {
    const url = new URL(route.request().url());
    asked.push(route.request().url());
    if (url.host !== "sokki.org") return route.abort();
    let file = path.join(SITE, decodeURIComponent(url.pathname));
    if (file.endsWith("/")) file = path.join(file, "index.html");
    try {
      const body = readFileSync(file);
      return route.fulfill({
        body,
        contentType: TYPES[path.extname(file)] ?? "application/octet-stream",
      });
    } catch {
      return route.fulfill({ status: 404, body: "" });
    }
  });
  return asked;
}

async function clipboard(page: Page) {
  return page.evaluate(() => navigator.clipboard.readText());
}

test.describe("copy page (Chromium)", () => {
  test.beforeEach(async ({ context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"], {
      origin: "https://sokki.org",
    });
  });

  test("copies the summary on open, sends nothing, and clears the address", async ({
    page,
    context,
  }) => {
    const asked = await serve(context);
    await page.goto(RUST_LINK);
    await expect(
      page.getByRole("heading", { name: "Zusammenfassung kopiert." }),
    ).toBeVisible();
    await expect(page.getByRole("button", { name: "✓ Kopiert" })).toBeVisible();
    expect(await clipboard(page)).toBe(RUST_TEXT);
    await expect(page.locator("[data-meta]")).toHaveText(
      "Wochenplanung Nordlicht",
    );
    await expect(page.locator("[data-text]")).toHaveText(RUST_TEXT.trimEnd());
    // The text is gone from the address bar.
    expect(page.url()).toBe("https://sokki.org/copy/");
    // Only the page and its own files were loaded, never with the text.
    for (const u of asked) {
      expect(new URL(u).host).toBe("sokki.org");
      expect(u).not.toContain("#");
      expect(u).not.toContain("H4sI");
    }
    const own = ["/copy/", "/copy/copy.js", "/favicon.svg", "/style.css"];
    for (const u of asked) expect(own).toContain(new URL(u).pathname);
  });

  test("a script injected into the page can't send the text anywhere", async ({
    page,
    context,
  }) => {
    const asked = await serve(context);
    await page.goto(link("t", "en", "[00:01] Ana: secret words"));
    await expect(
      page.getByRole("heading", { name: "Transcript copied." }),
    ).toBeVisible();
    // What an analytics beacon would do; the page's policy blocks all of it.
    const blocked = await page.evaluate(async () => {
      const tries: string[] = [];
      try {
        await fetch("/cdn-cgi/rum", { method: "POST", body: "x" });
        tries.push("fetch");
      } catch {}
      try {
        if (navigator.sendBeacon("/cdn-cgi/rum", "x")) tries.push("beacon?");
      } catch {}
      const s = document.createElement("script");
      s.src = "https://static.cloudflareinsights.com/beacon.min.js";
      document.body.append(s);
      await new Promise((r) => setTimeout(r, 300));
      return tries;
    });
    expect(blocked).not.toContain("fetch");
    for (const u of asked) {
      expect(u).not.toContain("cloudflareinsights");
      expect(u).not.toContain("/cdn-cgi/");
    }
  });

  test("the button copies again, in English", async ({ page, context }) => {
    await serve(context);
    await page.goto(link("s", "en", "Sync\n\nSummary\n\nWe met."));
    await page.evaluate(() => navigator.clipboard.writeText("something else"));
    await page.getByRole("button", { name: "✓ Copied" }).click();
    expect(await clipboard(page)).toBe("Sync\n\nSummary\n\nWe met.");
  });

  test("a link cut short says so instead of copying half", async ({
    page,
    context,
  }) => {
    await serve(context);
    const full = link(
      "t",
      "de",
      "Ein langer Satz aus dem Meeting. ".repeat(200) + "Ende.",
    );
    await page.goto(full.slice(0, full.length - 12));
    await expect(
      page.getByRole("heading", { name: "Der Link ist unvollständig." }),
    ).toBeVisible();
    expect(await clipboard(page)).not.toContain("Ende.");
  });

  test("no text: a plain note", async ({ page, context }) => {
    await serve(context);
    await page.goto("https://sokki.org/copy/");
    await expect(
      page.getByRole("heading", {
        name: /Nothing to copy here|Hier ist nichts zu kopieren/,
      }),
    ).toBeVisible();
  });

  test("a long transcript fits and copies whole", async ({ page, context }) => {
    await serve(context);
    const lines = Array.from(
      { length: 1200 },
      (_, i) =>
        `[${String(Math.floor(i / 10)).padStart(2, "0")}:${String(i % 60).padStart(2, "0")}] Sprecher ${i % 4}: Satz Nummer ${i} über den Lasttest und die Pressemail.`,
    );
    const text = lines.join("\n\n") + "\n";
    await page.goto(link("t", "de", text));
    await expect(
      page.getByRole("heading", { name: "Transkript kopiert." }),
    ).toBeVisible();
    expect(await clipboard(page)).toBe(text);
  });
});

test("Safari's engine: a tap copies", async () => {
  const browser = await webkit.launch();
  try {
    const context = await browser.newContext();
    await serve(context);
    const page = await context.newPage();
    await page.goto(RUST_LINK);
    // WebKit wants a tap before it writes the clipboard: the button is there.
    const button = page.locator("[data-copy]");
    await expect(button).toBeVisible();
    await expect(page.locator("[data-text]")).toHaveText(RUST_TEXT.trimEnd());
    await button.click();
    await expect(
      page.getByRole("heading", { name: "Zusammenfassung kopiert." }),
    ).toBeVisible();
  } finally {
    await browser.close();
  }
});
