// sokki.org/sponsor/ with what Sokki's "Feedback" puts into the fragment
// (src-tauri/src/feedback.rs): a bounty on a ticket (#bounty=…) and a
// what someone gave off the tiers above theirs (#credit=…&code=…). Served from the website
// folder under its real address, offline; Paddle.js and the Worker's
// /api/supporter/* are made up here.
import { test, expect, type BrowserContext, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SITE = path.join(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
  "website",
);
const TOKEN = "Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z";
const BOUNTY_IDS = '{"2":"pri_b2","5":"pri_b5","10":"pri_b10"}';

const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
};

// Records what the page asks Paddle for; the test completes the checkout.
const FAKE_PADDLE = `window.Paddle = {
  Environment: { set() {} },
  Initialize(o) { window.__paddle = o; },
  Checkout: { open(o) { (window.__opened ||= []).push(o); }, close() {} },
};`;

/** Serves sokki.org; `bountyIds` fills data-paddle-bounty. Returns the API calls. */
async function serve(
  context: BrowserContext,
  bountyIds?: string,
  api: Record<string, { status: number; body: unknown }> = {},
) {
  const calls: { path: string; body: unknown; url: string }[] = [];
  await context.route("**/*", (route) => {
    const req = route.request();
    const url = new URL(req.url());
    if (url.host === "cdn.paddle.com") {
      return route.fulfill({
        body: FAKE_PADDLE,
        contentType: "text/javascript",
      });
    }
    if (url.host !== "sokki.org") return route.abort();
    calls.push({
      path: url.pathname,
      body: req.postDataJSON?.() ?? null,
      url: req.url(),
    });
    if (url.pathname.startsWith("/api/")) {
      const a = api[url.pathname] ?? { status: 404, body: {} };
      return route.fulfill({
        status: a.status,
        body: JSON.stringify(a.body),
        contentType: "application/json",
      });
    }
    let file = path.join(SITE, decodeURIComponent(url.pathname));
    if (file.endsWith("/")) file = path.join(file, "index.html");
    try {
      let body = readFileSync(file, "utf8");
      if (bountyIds && file.endsWith("sponsor/index.html")) {
        body = body.replace(
          /data-paddle-bounty='[^']*'/,
          `data-paddle-bounty='${bountyIds}'`,
        );
      }
      return route.fulfill({
        body,
        contentType: TYPES[path.extname(file)] ?? "application/octet-stream",
      });
    } catch {
      return route.fulfill({ status: 404, body: "" });
    }
  });
  return calls;
}

const opened = (page: Page) =>
  page.evaluate(() => (window as any).__opened ?? []);

test.describe("sponsor page: bounty and credit", () => {
  test("as shipped: the bounty opens Paddle's checkout at once with the live price; the address is cleared", async ({
    page,
    context,
  }) => {
    const shipped = JSON.parse(
      /data-paddle-bounty='([^']*)'/.exec(
        readFileSync(path.join(SITE, "sponsor/index.html"), "utf8"),
      )![1],
    );
    for (const e of ["2", "5", "10"]) expect(shipped[e]).toMatch(/^pri_01/);
    const calls = await serve(context);
    await page.goto(
      `https://sokki.org/sponsor/?s=feedback#bounty=5&ticket=F-7K2QX&t=${TOKEN}`,
    );
    const panel = page.locator(".bounty");
    await expect(panel).toBeVisible();
    await expect(panel.locator(".bounty-title")).toHaveText(
      "Bounty on ticket F-7K2QX: €5",
    );
    await expect.poll(() => opened(page)).toHaveLength(1);
    const [o] = await opened(page);
    expect(o.items).toEqual([{ priceId: shipped["5"], quantity: 1 }]);
    expect(page.url()).toBe("https://sokki.org/sponsor/?s=feedback");
    for (const c of calls) expect(c.url).not.toContain(TOKEN);
    // The tiers are untouched.
    await expect(page.locator('[data-tier="community"]')).toHaveText(
      "Choose €29",
    );
  });

  test("without bounty prices the button says it opens soon", async ({
    page,
    context,
  }) => {
    await serve(context, '{"2":"","5":"","10":""}');
    await page.goto(`https://sokki.org/sponsor/#bounty=5&ticket=F-7K2QX&t=${TOKEN}`);
    const pay = page.locator(".bounty .bounty-pay");
    await expect(pay).toBeDisabled();
    await expect(pay).toHaveText("Opens soon");
    expect(await opened(page)).toHaveLength(0);
  });

  test("a bounty: Paddle gets Sokki's token, the page claims it, no code shows", async ({
    page,
    context,
  }) => {
    const calls = await serve(context, BOUNTY_IDS, {
      "/api/supporter/claim": {
        status: 200,
        body: { code: "sokki-x.y", paid: 500 },
      },
    });
    await page.goto(
      `https://sokki.org/sponsor/#bounty=5&ticket=F-7K2QX&t=${TOKEN}`,
    );
    const pay = page.locator(".bounty-pay");
    await expect(pay).toHaveText("Pay €5");
    // Paid at once: the checkout opens without a second click.
    await expect.poll(() => opened(page)).toHaveLength(1);
    const [o] = await opened(page);
    expect(o.items).toEqual([{ priceId: "pri_b5", quantity: 1 }]);
    expect(o.customData).toEqual({ t: TOKEN, ticket: "F-7K2QX" });
    expect(o.discountId).toBeUndefined();
    await page.evaluate(() =>
      (window as any).__paddle.eventCallback({
        name: "checkout.completed",
        data: { transaction_id: "txn_01abcdefghijklmnopqrstuvwx" },
      }),
    );
    await expect(page.locator(".bounty-msg")).toHaveText(
      "Sokki picks it up by itself, you can close this tab.",
    );
    await expect(page.locator(".bounty")).not.toContainText("sokki-x.y");
    await expect(page.locator(".done")).toBeHidden();
    const claim = calls.find((c) => c.path === "/api/supporter/claim");
    expect(claim?.body).toEqual({ txn: "txn_01abcdefghijklmnopqrstuvwx" });
    await page.screenshot({
      path: "test-results/feedback/10-sponsor-bounty-paid.png",
    });
  });

  test("a closed checkout opens again with the button", async ({ page, context }) => {
    await serve(context, BOUNTY_IDS);
    await page.goto(`https://sokki.org/sponsor/#bounty=10&ticket=F-7K2QX&t=${TOKEN}`);
    await expect.poll(() => opened(page)).toHaveLength(1);
    await page.locator(".bounty-pay").click();
    await expect.poll(() => opened(page)).toHaveLength(2);
  });

  test("a bad token or amount shows no bounty", async ({ page, context }) => {
    await serve(context, BOUNTY_IDS);
    await page.goto("https://sokki.org/sponsor/#bounty=7&t=" + TOKEN);
    await expect(page.locator(".bounty")).toBeHidden();
    await page.goto("https://sokki.org/sponsor/#bounty=5&t=short");
    await expect(page.locator(".bounty")).toBeHidden();
    await page.goto("https://sokki.org/sponsor/#bounty=constructor&t=" + TOKEN);
    await expect(page.locator(".bounty")).toBeHidden();
  });

  test("a bounty's thanks stand even if the claim fails, with no mail to write", async ({
    page,
    context,
  }) => {
    await serve(context, BOUNTY_IDS, {
      "/api/supporter/claim": { status: 402, body: { error: "not_paid" } },
    });
    await page.goto(
      `https://sokki.org/sponsor/#bounty=2&ticket=F-7K2QX&t=${TOKEN}`,
    );
    await expect.poll(() => opened(page)).toHaveLength(1);
    await page.evaluate(() =>
      (window as any).__paddle.eventCallback({
        name: "checkout.completed",
        data: { transaction_id: "txn_01abcdefghijklmnopqrstuvwx" },
      }),
    );
    const panel = page.locator(".bounty");
    await expect(panel.locator(".bounty-title")).toHaveText("Thank you!");
    await expect(panel.locator(".bounty-msg")).toHaveText(
      "Sokki picks it up by itself, you can close this tab.",
    );
    await page.waitForTimeout(300);
    await expect(panel).not.toContainText("hello@sokki.org");
    await expect(panel.locator(".bounty-msg")).toHaveText(
      "Sokki picks it up by itself, you can close this tab.",
    );
  });

  test("a bounty credit comes off every tier, with the bar toward Patron", async ({
    page,
    context,
  }) => {
    const calls = await serve(context, undefined, {
      "/api/supporter/credit": {
        status: 200,
        body: { given: 500, paid: 500, tier: "", discount: "dsc_01test" },
      },
    });
    await page.goto(
      "https://sokki.org/sponsor/?s=sidebar#credit=sokki-abc.def",
    );
    expect(page.url()).toBe("https://sokki.org/sponsor/?s=sidebar");
    const given = page.locator(".given");
    await expect(given.locator("p")).toHaveText(
      "You've given €5 so far. It comes off every tier above yours.",
    );
    await expect(given.getByRole("meter")).toHaveAttribute(
      "aria-valuenow",
      "5",
    );
    await expect(given.locator(".marks span")).toHaveText([
      "Supporter €15",
      "Community €29",
      "Patron €59",
    ]);
    await expect(page.locator(".tier .price")).toHaveText([
      "€15€10",
      "€29€24",
      "€59€54",
    ]);
    const community = page.locator('[data-tier="community"]');
    await expect(community).toHaveText("Choose €24");
    const credit = calls.find((c) => c.path === "/api/supporter/credit");
    expect(credit?.body).toEqual({ credit: "sokki-abc.def" });
    await community.click();
    await expect.poll(() => opened(page)).toHaveLength(1);
    const [o] = await opened(page);
    expect(o.discountId).toBe("dsc_01test");
    expect(o.customData).toBeUndefined();
  });

  test("a supporter with a bounty: an upgrade pays the difference", async ({
    page,
    context,
  }) => {
    const calls = await serve(context, undefined, {
      "/api/supporter/credit": {
        status: 200,
        body: {
          given: 2000,
          paid: 500,
          tier: "supporter",
          discount: "dsc_01up",
        },
      },
    });
    await page.goto(
      "https://sokki.org/sponsor/?s=feedback#credit=sokki-abc.def&code=sokki-x.y",
    );
    expect(page.url()).toBe("https://sokki.org/sponsor/?s=feedback");
    await expect(page.locator(".given p")).toHaveText(
      "You've given €20 so far. It comes off every tier above yours.",
    );
    await expect(page.locator(".given .marks .reached")).toHaveText([
      "Supporter €15",
    ]);
    await expect(page.locator('[data-tier="supporter"]')).toHaveText(
      "Your tier",
    );
    await expect(page.locator('[data-tier="supporter"]')).toBeDisabled();
    await expect(page.locator(".tier .price")).toHaveText([
      "€15",
      "€29€9",
      "€59€39",
    ]);
    const credit = calls.find((c) => c.path === "/api/supporter/credit");
    expect(credit?.body).toEqual({
      credit: "sokki-abc.def",
      code: "sokki-x.y",
    });
    await page.screenshot({
      path: "test-results/feedback/11-sponsor-credit.png",
      fullPage: true,
    });
  });
});
