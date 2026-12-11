// The Worker never turns a GitHub Pages hiccup or a counting failure into a
// server error: node --test website-counter/test/page.test.mjs
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import worker from "../src/index.js";

const realFetch = globalThis.fetch;
afterEach(() => (globalThis.fetch = realFetch));

const BROWSER =
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 Safari/605.1.15";
const GOOGLEBOT =
  "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";
const html = () =>
  new Response("<h1>Sokki</h1>", {
    headers: { "content-type": "text/html; charset=utf-8" },
  });

/** fetch answers from a script: an Error is thrown, anything else returned. Calls to PostHog always work. */
function upstream(...script) {
  const calls = [];
  globalThis.fetch = async (req) => {
    const u = typeof req === "string" ? req : req.url;
    if (u.includes("posthog")) return new Response("{}");
    calls.push(u);
    const next = script.shift();
    if (next instanceof Error) throw next;
    return next();
  };
  return calls;
}

function ctx() {
  const c = { passThrough: false, waits: [] };
  c.passThroughOnException = () => (c.passThrough = true);
  c.waitUntil = (p) => c.waits.push(p);
  return c;
}

const env = (salts = new Map()) => ({
  POSTHOG_HOST: "https://posthog.test",
  POSTHOG_KEY: "phc_test",
  SALTS: {
    get: async (k) => salts.get(k) ?? null,
    put: async (k, v) => salts.set(k, v),
  },
});
const get = (path, ua = GOOGLEBOT, method = "GET") =>
  new Request(`https://sokki.org${path}`, {
    method,
    headers: { "user-agent": ua },
  });

test("a failed GitHub Pages fetch is tried again and the page is served", async () => {
  const calls = upstream(new TypeError("Network connection lost."), html);
  const c = ctx();
  const res = await worker.fetch(get("/privacy/"), env(), c);
  assert.equal(res.status, 200);
  assert.equal(calls.length, 2);
  assert.ok(c.passThrough, "passThroughOnException is on");
});

test("a 503 from GitHub Pages is tried again, also for HEAD", async () => {
  for (const method of ["GET", "HEAD"]) {
    upstream(() => new Response("busy", { status: 503 }), html);
    const res = await worker.fetch(
      get("/get/", GOOGLEBOT, method),
      env(),
      ctx(),
    );
    assert.equal(res.status, 200, method);
  }
});

test("when GitHub Pages fails twice, the request passes through to it instead of error 1101", async () => {
  upstream(new TypeError("boom"), new TypeError("boom"));
  const c = ctx();
  await assert.rejects(worker.fetch(get("/"), env(), c));
  assert.ok(c.passThrough, "Cloudflare sends the request on to the origin");
});

test("a 404 is not retried", async () => {
  const calls = upstream(() => new Response("nope", { status: 404 }));
  const res = await worker.fetch(get("/nope"), env(), ctx());
  assert.equal(res.status, 404);
  assert.equal(calls.length, 1);
});

test("counting that fails never breaks a page or a link", async () => {
  upstream(html);
  const broken = {
    ...env(),
    SALTS: {
      get: async () => {
        throw new Error("KV down");
      },
      put: async () => {},
    },
  };
  const c = ctx();
  const res = await worker.fetch(get("/", BROWSER), broken, c);
  assert.equal(res.status, 200);
  await Promise.all(c.waits); // must not reject
  assert.equal(c.waits.length, 1, "a browser's page view is counted");

  const d = ctx();
  const link = await worker.fetch(
    get("/download", BROWSER),
    { ...broken, SALTS: null },
    d,
  );
  assert.equal(link.status, 302);
  await Promise.all(d.waits);
});

test("Googlebot is served and not counted", async () => {
  upstream(html);
  const c = ctx();
  const res = await worker.fetch(get("/"), env(), c);
  assert.equal(res.status, 200);
  assert.equal(c.waits.length, 0);
});

// Real visits: an entry page's pixel says so (/px?e=1); a click inside the site doesn't.
const page = (path, ua, referer) =>
  new Request(`https://sokki.org${path}`, { headers: { "user-agent": ua, ...(referer ? { referer } : {}) } });
const withPixel = () =>
  new Response('<p>x</p><img src="/px" alt="" width="1" height="1" class="px">', {
    headers: { "content-type": "text/html; charset=utf-8", etag: '"a"', "last-modified": "x", "cache-control": "max-age=600" },
  });

test("an entry page carries /px?e=1 and isn't reused from the browser cache", async () => {
  upstream(withPixel);
  const res = await worker.fetch(page("/", BROWSER, "https://news.ycombinator.com/"), env(), ctx());
  const body = await res.text();
  assert.match(body, /src="\/px\?e=1"/);
  assert.equal(res.headers.get("cache-control"), "no-cache");
  assert.equal(res.headers.get("etag"), null);
  assert.equal(res.headers.get("last-modified"), null);
});

test("a click from another sokki.org page keeps the plain pixel", async () => {
  upstream(withPixel);
  const res = await worker.fetch(page("/get/", BROWSER, "https://sokki.org/"), env(), ctx());
  assert.match(await res.text(), /src="\/px"/);
});

test("the pixel with e=1 counts a real visit, without it a plain render", async () => {
  for (const [q, entry] of [["?e=1", true], ["", undefined]]) {
    const sent = [];
    globalThis.fetch = async (_u, init) => {
      sent.push(...JSON.parse(init.body).batch);
      return new Response("{}");
    };
    const c = ctx();
    await worker.fetch(page("/px" + q, BROWSER, "https://sokki.org/get/"), env(), c);
    await Promise.all(c.waits);
    assert.equal(sent[0].event, "web_render");
    assert.equal(sent[0].properties.entry, entry);
    assert.equal(sent[0].properties.$pathname, "/get/");
  }
});

// Section reach: a lazy pixel per section (/px?sec=<name>), a plain count.
async function pixelEvents(path, referer, ua = BROWSER) {
  const sent = [];
  globalThis.fetch = async (_u, init) => {
    sent.push(...JSON.parse(init.body).batch);
    return new Response("{}");
  };
  const c = ctx();
  const res = await worker.fetch(page(path, ua, referer), env(), c);
  await Promise.all(c.waits);
  return { res, sent };
}

test("a section pixel counts web_section with page, section and link tag, nothing else", async () => {
  const { res, sent } = await pixelEvents("/px?sec=meetings", "https://sokki.org/?s=hn");
  assert.equal(res.headers.get("content-type"), "image/gif");
  assert.equal(sent.length, 1);
  assert.equal(sent[0].event, "web_section");
  assert.equal(sent[0].distinct_id, "sokki-website");
  const { $pathname, section, link_tag, ...rest } = sent[0].properties;
  assert.deepEqual([$pathname, section, link_tag], ["/", "meetings", "hn"]);
  assert.deepEqual(Object.keys(rest).sort(), ["$geoip_disable", "$lib", "$process_person_profile"]);
});

test("a section pixel with a crafted name, from another site or from a bot counts nothing", async () => {
  for (const [path, ref, ua] of [
    ["/px?sec=Hello%20World", "https://sokki.org/", BROWSER],
    ["/px?sec=" + "a".repeat(41), "https://sokki.org/", BROWSER],
    ["/px?sec=", "https://sokki.org/", BROWSER],
    ["/px?sec=meetings", "https://evil.example/", BROWSER],
    ["/px?sec=meetings", "https://sokki.org/", GOOGLEBOT],
  ]) {
    const { res, sent } = await pixelEvents(path, ref, ua);
    assert.equal(res.status, 200, path);
    assert.equal(sent.length, 0, `${path} ${ref} ${ua.slice(0, 20)}`);
  }
});

test("only the end-of-page pixel becomes the entry pixel, not a section pixel before it", async () => {
  upstream(
    () =>
      new Response(
        '<img src="/px?sec=meetings" loading="lazy" alt="" width="1" height="1" class="px"><img src="/px" alt="" width="1" height="1" class="px">',
        { headers: { "content-type": "text/html" } },
      ),
  );
  const body = await (await worker.fetch(page("/", BROWSER, "https://news.ycombinator.com/"), env(), ctx())).text();
  assert.match(body, /src="\/px\?sec=meetings"/);
  assert.match(body, /src="\/px\?e=1"/);
});

// The Windows installer reaches a release about an hour after the Mac files.
const releases = (...list) => () =>
  new Response(JSON.stringify(list), { headers: { "content-type": "application/json" } });
const rel = (tag, names) => ({
  tag_name: tag,
  draft: false,
  prerelease: false,
  assets: names.map((name) => ({ name, browser_download_url: `https://github.com/feynnon/sokki/releases/download/${tag}/${name}` })),
});

test("/download/windows links the newest release that has the Windows installer", async () => {
  upstream(releases(rel("v0.2.153", ["Sokki-arm64.zip", "latest.json"]), rel("v0.2.152", ["Sokki-arm64.zip", "Sokki-x64-setup.exe"])));
  const c = ctx();
  const res = await worker.fetch(get("/download/windows", BROWSER), env(), c);
  assert.equal(res.status, 302);
  assert.equal(res.headers.get("location"), "https://github.com/feynnon/sokki/releases/download/v0.2.152/Sokki-x64-setup.exe");
  assert.equal(c.waits.length, 1, "the click is counted");
  await Promise.all(c.waits);
});

test("once the newest release has it, /download/windows/ links that one", async () => {
  upstream(releases(rel("v0.2.153", ["Sokki-x64-setup.exe"]), rel("v0.2.152", ["Sokki-x64-setup.exe"])));
  const res = await worker.fetch(get("/download/windows/", BROWSER), env(), ctx());
  assert.equal(res.headers.get("location"), "https://github.com/feynnon/sokki/releases/download/v0.2.153/Sokki-x64-setup.exe");
});

test("when GitHub's API fails, /download/windows falls back to the latest release's installer", async () => {
  for (const answer of [new TypeError("down"), () => new Response("rate limited", { status: 403 })]) {
    upstream(answer);
    const res = await worker.fetch(get("/download/windows", BROWSER), env(), ctx());
    assert.equal(res.status, 302);
    assert.equal(res.headers.get("location"), "https://github.com/feynnon/sokki/releases/latest/download/Sokki-x64-setup.exe");
  }
});

test("the old Windows preview links go to the live pages", async () => {
  upstream();
  for (const [from, to] of [["/win-preview/get/", "/get/"], ["/win-preview/", "/"], ["/win-preview", "/"], ["/win-preview/?os=windows", "/?os=windows"]]) {
    const res = await worker.fetch(get(from, BROWSER), env(), ctx());
    assert.equal(res.status, 301, from);
    assert.equal(res.headers.get("location"), `https://sokki.org${to}`, from);
  }
});

test("/omarchy serves the installer as plain text and counts it without anything from the request", async () => {
  const sent = [];
  globalThis.fetch = async (req, init) => {
    const u = typeof req === "string" ? req : req.url;
    if (u.includes("posthog")) {
      sent.push(JSON.parse(typeof req === "string" ? init.body : await req.text()));
      return new Response("{}");
    }
    assert.equal(u, "https://raw.githubusercontent.com/feynnon/sokki/main/packaging/omarchy/install.sh");
    return new Response("#!/bin/bash\necho hi\n");
  };
  const c = ctx();
  const res = await worker.fetch(get("/omarchy", "curl/8.10.1"), env(), c);
  assert.equal(res.status, 200);
  assert.match(res.headers.get("content-type"), /^text\/plain/);
  assert.equal(await res.text(), "#!/bin/bash\necho hi\n");
  await Promise.all(c.waits);
  const events = sent.flatMap((b) => b.batch || [b]);
  assert.equal(events.length, 1);
  assert.equal(events[0].event, "omarchy_install");
  assert.equal(events[0].distinct_id, "sokki-website");
  assert.deepEqual(Object.keys(events[0].properties).sort(), ["$geoip_disable", "$lib", "$process_person_profile"]);
});

test("when GitHub fails, /omarchy/ answers with a script that says so", async () => {
  upstream(() => new Response("nope", { status: 500 }));
  const res = await worker.fetch(get("/omarchy/", "curl/8.10.1"), env(), ctx());
  assert.equal(res.status, 503);
  const body = await res.text();
  assert.match(body, /^#!\/bin\/bash\n/);
  assert.match(body, /exit 1/);
});
