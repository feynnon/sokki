// The update feed passes GitHub's latest.json on and counts Sokki's own
// update checks as a plain number: node --test website-counter/test/feed.test.mjs
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import worker from "../src/index.js";

const realFetch = globalThis.fetch;
afterEach(() => (globalThis.fetch = realFetch));

const APP = "tauri-plugin-updater/2.10.1";
const BROWSER = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 Safari/605.1.15";
const LATEST = JSON.stringify({ version: "0.2.112", platforms: {} });

/** GitHub answers with `answer` (an Error is thrown); PostHog batches are collected. */
function stub(answer) {
  const sent = [];
  const github = [];
  globalThis.fetch = async (req, init) => {
    const u = typeof req === "string" ? req : req.url;
    if (u.includes("posthog")) {
      sent.push(...JSON.parse(init.body).batch);
      return new Response("{}");
    }
    github.push(u);
    if (answer instanceof Error) throw answer;
    return answer();
  };
  return { sent, github };
}

function ctx() {
  const c = { waits: [] };
  c.passThroughOnException = () => {};
  c.waitUntil = (p) => c.waits.push(p);
  return c;
}

const env = () => {
  const salts = new Map();
  return {
    POSTHOG_HOST: "https://posthog.test",
    POSTHOG_KEY: "phc_test",
    SALTS: { get: async (k) => salts.get(k) ?? null, put: async (k, v) => salts.set(k, v) },
  };
};

const check = (query, ua = APP, ip = "192.0.2.1") =>
  new Request(`https://sokki.org/update/latest.json${query}`, {
    headers: { "user-agent": ua, "cf-connecting-ip": ip },
  });

test("the app gets GitHub's latest.json and its check is a plain count", async () => {
  const { sent, github } = stub(() => new Response(LATEST));
  const c = ctx();
  const res = await worker.fetch(check(""), env(), c);
  assert.equal(res.status, 200);
  assert.equal(await res.text(), LATEST);
  assert.match(github[0], /releases\/latest\/download\/latest\.json$/);
  await Promise.all(c.waits);
  assert.equal(sent.length, 1);
  const [e] = sent;
  assert.equal(e.event, "app_check");
  assert.equal(e.distinct_id, "sokki-app", "no number made from the IP");
  assert.deepEqual(Object.keys(e.properties).sort(), ["$geoip_disable", "$lib", "$process_person_profile"]);
  assert.ok(!JSON.stringify(e).includes("192.0.2.1"));
});

test("a browser opening the feed is served but not counted", async () => {
  stub(() => new Response(LATEST));
  const c = ctx();
  const res = await worker.fetch(check("", BROWSER), env(), c);
  assert.equal(res.status, 200);
  assert.equal(c.waits.length, 0);
});

test("when GitHub fails, the feed answers 502 so the app falls back to GitHub", async () => {
  for (const answer of [() => new Response("nope", { status: 404 }), new TypeError("down")]) {
    const { sent } = stub(answer);
    const c = ctx();
    const res = await worker.fetch(check("?v=0.2.111"), env(), c);
    assert.equal(res.status, 502);
    await Promise.all(c.waits);
    assert.equal(sent.length, 0, "a failed check is not counted");
  }
});

const dl = (u, ua = "ureq/3.0.12") =>
  new Request(`https://sokki.org/dl?u=${encodeURIComponent(u)}`, {
    headers: { "user-agent": ua, "cf-connecting-ip": "192.0.2.9", range: "bytes=100-" },
  });

test("a model download is counted by file name and redirected to its host", async () => {
  const { sent, github } = stub(() => new Response("never"));
  const c = ctx();
  const to = "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf?download=true";
  const res = await worker.fetch(dl(to), env(), c);
  assert.equal(res.status, 302);
  assert.equal(res.headers.get("location"), to);
  assert.equal(github.length, 0, "the file itself never passes through the Worker");
  await Promise.all(c.waits);
  assert.equal(sent[0].event, "model_download");
  assert.equal(sent[0].properties.file, "Qwen3.5-9B-Q4_K_M.gguf");
  assert.equal(sent[0].properties.repo, "unsloth/Qwen3.5-9B-GGUF");
  assert.equal(sent[0].distinct_id, "sokki-app");
  assert.ok(!JSON.stringify(sent).includes("192.0.2.9"));
});

test("other hosts are refused, so nobody can use sokki.org as a redirector", async () => {
  stub(() => new Response("never"));
  for (const to of ["https://evil.test/x", "https://huggingface.co.evil.test/x", "javascript:alert(1)", ""]) {
    const c = ctx();
    const res = await worker.fetch(dl(to), env(), c);
    assert.equal(res.status, 403, to);
    assert.equal(c.waits.length, 0);
  }
});

test("a page view is a plain count: page, referring domain and tag, nothing about the visitor", async () => {
  const { sent } = stub(() => new Response("<h1>Sokki</h1>", { headers: { "content-type": "text/html" } }));
  const c = ctx();
  const req = new Request("https://sokki.org/get/?s=hn&x=private", {
    headers: { "user-agent": BROWSER, "cf-connecting-ip": "192.0.2.5", referer: "https://news.ycombinator.com/item?id=1" },
  });
  const res = await worker.fetch(req, env(), c);
  assert.equal(res.status, 200);
  await Promise.all(c.waits);
  const [e] = sent;
  assert.equal(e.event, "$pageview");
  assert.equal(e.distinct_id, "sokki-website");
  assert.equal(e.properties.$referring_domain, "news.ycombinator.com");
  assert.equal(e.properties.link_tag, "hn");
  assert.equal(e.properties.$current_url, "https://sokki.org/get/?s=hn");
  const all = JSON.stringify(e);
  for (const leak of ["192.0.2.5", "Safari", "item?id", "private", "$session_id", "$browser", "$geoip_country_code"]) {
    assert.ok(!all.includes(leak), leak);
  }
});

test("the pixel counts the page that loaded it, nothing about the visitor", async () => {
  const { sent } = stub(() => new Response("never"));
  const c = ctx();
  const req = new Request("https://sokki.org/px", {
    headers: { "user-agent": BROWSER, "cf-connecting-ip": "192.0.2.6", referer: "https://sokki.org/get/?s=ph" },
  });
  const res = await worker.fetch(req, env(), c);
  assert.equal(res.headers.get("content-type"), "image/gif");
  await Promise.all(c.waits);
  assert.equal(sent[0].event, "web_render");
  assert.equal(sent[0].distinct_id, "sokki-website");
  assert.equal(sent[0].properties.$pathname, "/get/");
  assert.equal(sent[0].properties.link_tag, "ph");
  assert.ok(!JSON.stringify(sent).includes("192.0.2.6"));
});

test("a bot loading the pixel, or a pixel from another site, isn't counted", async () => {
  stub(() => new Response("never"));
  for (const [ua, ref] of [["Googlebot/2.1", "https://sokki.org/"], [BROWSER, "https://evil.test/"]]) {
    const c = ctx();
    await worker.fetch(new Request("https://sokki.org/px", { headers: { "user-agent": ua, referer: ref } }), env(), c);
    assert.equal(c.waits.length, 0, ua + ref);
  }
});

test("a click between sokki.org pages records the page it came from", async () => {
  const { sent } = stub(() => new Response("<p>x</p>", { headers: { "content-type": "text/html" } }));
  const c = ctx();
  await worker.fetch(new Request("https://sokki.org/get/", { headers: { "user-agent": BROWSER, referer: "https://sokki.org/why-free/" } }), env(), c);
  await Promise.all(c.waits);
  assert.equal(sent[0].properties.from_path, "/why-free/");
});
