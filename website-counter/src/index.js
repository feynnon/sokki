// sokki.org's page count. This Worker sits in front of the website (GitHub
// Pages) and counts each page as it is delivered, so visitors' browsers run
// no tracking script and get no cookie. Each count goes to PostHog (EU).
//
// Sent per page view: the page, the referring site's domain and the link's
// tag (?s=note, utm_*), under one fixed id. Nothing about the visitor: no IP
// address, no number made from it, no country, browser or device.
//
//   sokki.org/download  counts a click, then redirects to the latest release
//   sokki.org/win-preview/…
//                       the hidden preview of the Windows launch (testers got
//                       its link, 11 Dec 2026): 301 to the same page live
//   sokki.org/download/windows
//                       counts a click, then redirects to the Windows installer
//                       of the newest release that has one (it reaches a
//                       release about an hour after the Mac files)
//   sokki.org/omarchy   the Omarchy installer (`curl -fsSL sokki.org/omarchy | bash`):
//                       packaging/omarchy/install.sh from the repository, as
//                       plain text, and a plain count of installs
//   sokki.org/github    counts a click, then redirects to the repository
//   sokki.org/sponsor/github
//                       counts a click, then redirects to GitHub Sponsors
//   POST sokki.org/api/supporter/claim
//                       a paid Paddle checkout in, a supporter code out (supporter.js)
//   POST sokki.org/api/supporter/perks
//                       GitHub name / credits name for the higher tiers
//   POST sokki.org/api/supporter/bounty, /credit, /merge
//                       a bounty's code for the app; what was given taken
//                       off the tiers above; bounties adding up to a tier
//                       (supporter.js)
//   POST sokki.org/api/paddle/webhook
//                       Paddle's signed transaction.completed: stores a
//                       bounty for the app without the page (supporter.js)
//   sokki.org/update/latest.json
//                       the app's update feed: passes GitHub's latest.json on
//                       and adds one to a plain count of checks (nothing from
//                       the request is kept). On any failure the app falls back
//                       to GitHub (second endpoint in tauri.conf.json).
//   sokki.org/px        an <img> at the end of each page: a plain count of
//                       rendered views (browsers, mostly not bots)
//   sokki.org/px?sec=<name>
//                       a lazy <img> in a section of a page: the browser loads
//                       it as the section nears the screen, a plain count of
//                       how many views reach that section
//   sokki.org/dl?u=<url>
//                       a model download from the app: counts the file's
//                       name (nothing about who asked), then redirects to the file on Hugging Face or
//                       blob.handy.computer (403 for any other host, so the
//                       app downloads it directly)
//   every hour          counts new zip downloads from GitHub's release numbers
//                       (the Terminal install downloads the zip too)

import {
  BOUNTY_PATH,
  CLAIM_PATH,
  CREDIT_PATH,
  MERGE_PATH,
  PERKS_PATH,
  SLACK_PATH,
  WEBHOOK_PATH,
  bountyCode,
  claim,
  credit,
  merge,
  perks,
  slack,
  webhook,
} from "./supporter.js";
import { countSales } from "./sales.js";

const RELEASES = "https://github.com/feynnon/sokki/releases/latest";
const REPO = "https://github.com/feynnon/sokki";
const RELEASES_API = "https://api.github.com/repos/feynnon/sokki/releases?per_page=100";
const FEED_PATH = "/update/latest.json";
const FEED_UPSTREAM = "https://github.com/feynnon/sokki/releases/latest/download/latest.json";
// Only Sokki's own updater counts as an app (tauri-plugin-updater/<version>).
const UPDATER = /^tauri-plugin-updater\//;
const DL_PATH = "/dl";
// An <img> at the end of every page: browsers that render the page load it,
// most bots don't. A plain count of the page it sits on (DSK OH Digitale
// Dienste Rz. 88, "einfaches Zählpixel").
const PIXEL_PATH = "/px";
const GIF = Uint8Array.from(atob("R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7"), (c) => c.charCodeAt(0));
// Where model files live; sokki.org/dl redirects only there.
const MODEL_HOSTS = ["https://huggingface.co/", "https://blob.handy.computer/"];
// The Windows installer's fixed name in every release (scripts/windows/build-release.sh).
const WIN_PATH = "/download/windows";
const WIN_EXE = "Sokki-x64-setup.exe";
const WIN_LATEST = `${RELEASES}/download/${WIN_EXE}`;
// The Omarchy installer, served at sokki.org/omarchy.
const OMARCHY_PATH = "/omarchy";
const OMARCHY_SCRIPT = "https://raw.githubusercontent.com/feynnon/sokki/main/packaging/omarchy/install.sh";
const RECENT_RELEASES_API = "https://api.github.com/repos/feynnon/sokki/releases?per_page=10";
const GITHUB_SPONSORS = "https://github.com/sponsors/feynnon";
const LINKS = {
  "/download": [RELEASES, "download_click"],
  "/github": [REPO, "github_click"],
  "/sponsor/github": [GITHUB_SPONSORS, "sponsors_click"],
};

// Not people: crawlers, link previews, scripts, monitors.
const BOT =
  /bot|crawl|spider|slurp|preview|facebookexternalhit|embedly|whatsapp|telegram|discord|slack|skype|vkshare|pinterest|quora|curl|wget|python|go-http|java\/|okhttp|axios|node-fetch|undici|headless|lighthouse|pagespeed|monitor|uptime|scan|httpclient|libwww|feedfetcher|validator|^$/i;
const TAGS = ["s", "utm_source", "utm_medium", "utm_campaign", "utm_content", "utm_term", "ref"];

export default {
  async fetch(req, env, ctx) {
    // If this code throws anyway, Cloudflare sends the request on to GitHub
    // Pages instead of answering with error 1101 (a 5xx for search engines).
    ctx.passThroughOnException();
    const url = new URL(req.url);
    if (url.pathname === CLAIM_PATH) return claim(req, env, ctx);
    if (url.pathname === PERKS_PATH) return perks(req, env);
    if (url.pathname === BOUNTY_PATH) return bountyCode(req, env);
    if (url.pathname === CREDIT_PATH) return credit(req, env);
    if (url.pathname === MERGE_PATH) return merge(req, env);
    if (url.pathname === WEBHOOK_PATH) return webhook(req, env, ctx);
    if (url.pathname === SLACK_PATH) {
      // A Community or Patron supporter got the Slack join link: a plain count
      // under a fixed id, nothing about who (the dashboard's "Slack" number).
      const res = await slack(req, env);
      if (res.status === 200 && env.POSTHOG_KEY) ctx.waitUntil(tally(env, "slack_invite").catch(() => {}));
      return res;
    }
    if (url.pathname === FEED_PATH) return feed(req, env, ctx, url);
    if (url.pathname === DL_PATH) return modelDownload(req, env, ctx, url);
    if (url.pathname === PIXEL_PATH) return pixel(req, env, ctx, url);
    if (url.pathname.replace(/\/$/, "") === WIN_PATH) return windowsDownload(req, env, ctx, url);
    if (url.pathname.replace(/\/$/, "") === OMARCHY_PATH) return omarchyInstaller(env, ctx);
    if (url.pathname === "/win-preview" || url.pathname.startsWith("/win-preview/")) {
      return Response.redirect(`${url.origin}${url.pathname.slice("/win-preview".length) || "/"}${url.search}`, 301);
    }
    const link = LINKS[url.pathname.replace(/\/$/, "")];
    if (link) {
      const [to, event] = link;
      countLater(ctx, req, env, url, event);
      return Response.redirect(to, 302);
    }
    // In production the request goes on to GitHub Pages; ORIGIN is for `wrangler dev`.
    const upstream = env.ORIGIN ? new Request(env.ORIGIN + url.pathname + url.search, req) : req;
    const res = await page(upstream);
    if (res.status === 200 && (res.headers.get("content-type") || "").startsWith("text/html")) {
      countLater(ctx, req, env, url, "$pageview");
      return markEntry(req, url, res);
    }
    return res;
  },

  async scheduled(_event, env, ctx) {
    ctx.waitUntil(countDownloads(env));
    ctx.waitUntil(countSales(env, send).catch((e) => console.log("sales failed", String(e))));
  },
};

/**
 * The page from GitHub Pages. A failed fetch or a 5xx is tried once more, so
 * a short hiccup there doesn't reach visitors or Google as a server error.
 */
export async function page(req) {
  const again = req.method === "GET" || req.method === "HEAD";
  try {
    const res = await fetch(req.clone());
    if (res.status < 500 || !again) return res;
    res.body?.cancel();
    console.log("upstream", res.status, new URL(req.url).pathname);
  } catch (e) {
    if (!again) throw e;
    console.log("upstream failed", String(e), new URL(req.url).pathname);
  }
  return fetch(req);
}

/**
 * The Windows download. The installer is built after the Mac release
 * (.github/workflows/windows-release.yml, on the release tag), so for about
 * an hour the latest release has none: this links the newest release that
 * has it. GitHub's answer is cached five minutes; if it fails, the link goes
 * to the latest release's installer as before.
 */
export async function windowsDownload(req, env, ctx, url) {
  countLater(ctx, req, env, url, "download_click");
  let to = WIN_LATEST;
  try {
    const res = await fetch(RECENT_RELEASES_API, {
      headers: { "User-Agent": "sokki-website-counter", Accept: "application/vnd.github+json" },
      cf: { cacheTtl: 300, cacheEverything: true },
    });
    if (res.ok) {
      for (const release of await res.json()) {
        if (release.draft || release.prerelease) continue;
        const exe = (release.assets || []).find((a) => a.name === WIN_EXE);
        if (exe?.browser_download_url?.startsWith("https://github.com/feynnon/sokki/releases/download/")) {
          to = exe.browser_download_url;
          break;
        }
      }
    } else {
      res.body?.cancel();
      console.log("windows download: github", res.status);
    }
  } catch (e) {
    console.log("windows download failed", String(e));
  }
  return Response.redirect(to, 302);
}

/**
 * The Omarchy installer as plain text, so `curl -fsSL sokki.org/omarchy | bash`
 * runs it and a browser shows it. From the public repository (cached five
 * minutes); a plain count of fetches under the fixed id, nothing from the
 * request (curl is no browser, so the page count would skip it). If GitHub
 * fails, a script that says so, so `| bash` prints a reason instead of
 * running an error page.
 */
export async function omarchyInstaller(env, ctx) {
  const text = { "content-type": "text/plain; charset=utf-8", "cache-control": "public, max-age=300" };
  try {
    const res = await fetch(OMARCHY_SCRIPT, { cf: { cacheTtl: 300, cacheEverything: true } });
    if (res.ok) {
      if (env.POSTHOG_KEY) ctx.waitUntil(tally(env, "omarchy_install", {}, "sokki-website").catch(() => {}));
      return new Response(res.body, { status: 200, headers: text });
    }
    res.body?.cancel();
    console.log("omarchy installer: github", res.status);
  } catch (e) {
    console.log("omarchy installer failed", String(e));
  }
  const fallback = `#!/bin/bash\necho "sokki.org could not reach GitHub just now. Try again, or: curl -fsSL ${OMARCHY_SCRIPT} | bash" >&2\nexit 1\n`;
  return new Response(fallback, { status: 503, headers: { ...text, "cache-control": "no-store" } });
}

/**
 * The update feed. A non-2xx answer makes the app try GitHub directly, so
 * nothing here can stop an update; counting runs after the answer.
 */
async function feed(req, env, ctx, url) {
  let res;
  try {
    res = await fetch(FEED_UPSTREAM, { cf: { cacheTtl: 120, cacheEverything: true } });
  } catch (e) {
    console.log("feed failed", String(e));
    return new Response("feed unavailable", { status: 502 });
  }
  if (!res.ok) {
    res.body?.cancel();
    return new Response("feed unavailable", { status: 502 });
  }
  const body = await res.text();
  // A plain counter: one event per check, with no visitor number, version,
  // country or anything else from the request (§ 25 TDDDG; see
  // docs/research/update-count-legal-2026-12.md).
  if (req.method === "GET" && UPDATER.test(req.headers.get("user-agent") || "")) {
    ctx.waitUntil(tally(env, "app_check").catch(() => {}));
  }
  return new Response(body, {
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });
}

/**
 * A model download: count the file, then redirect. A resumed download asks
 * again (with Range), so one download can count more than once.
 */
function modelDownload(req, env, ctx, url) {
  const to = url.searchParams.get("u") || "";
  if (!MODEL_HOSTS.some((h) => to.startsWith(h)) || to.length > 600) {
    return new Response("not a model file", { status: 403 });
  }
  if (req.method === "GET") {
    // The file the app asked for, and nothing about who asked.
    const path = new URL(to).pathname;
    const file = path.split("/").pop().slice(0, 120);
    const repo = to.startsWith("https://huggingface.co/") ? path.split("/").slice(1, 3).join("/") : "";
    ctx.waitUntil(tally(env, "model_download", { file, repo }).catch(() => {}));
  }
  return Response.redirect(to, 302);
}

/**
 * A plain count of one of the app's own requests: the event and what the
 * request itself asked for, under a fixed id. No IP address, no number made
 * from it, no device data (§ 25 TDDDG, DSK OH Digitale Dienste Rz. 88).
 */
async function tally(env, event, props = {}, id = "sokki-app") {
  await send(env, [
    {
      event,
      distinct_id: id,
      properties: { ...props, $process_person_profile: false, $geoip_disable: true, $lib: "sokki-website-counter" },
      timestamp: new Date().toISOString(),
    },
  ]);
}

/**
 * A page that starts a visit (the request didn't come from a sokki.org page)
 * gets the pixel as /px?e=1, so a rendered entry page counts as one real
 * visit ("web_render" with entry: true). Still a plain count of the page:
 * the referrer is only compared with sokki.org, as for $referring_domain.
 * The page then must not come back from the browser's cache, or a later
 * click inside the site would reuse the entry version: no-cache, and no
 * validators, so the browser fetches it again (GitHub Pages sets max-age=600).
 */
export async function markEntry(req, url, res) {
  if (req.method !== "GET") return res;
  let entry = true;
  try {
    entry = new URL(req.headers.get("referer") || "").hostname !== url.hostname;
  } catch {}
  const body = await res.text();
  const headers = new Headers(res.headers);
  headers.set("cache-control", "no-cache");
  headers.delete("etag");
  headers.delete("last-modified");
  headers.delete("content-length");
  const out = entry ? body.replace('<img src="/px"', '<img src="/px?e=1"') : body;
  return new Response(out, { status: res.status, headers });
}

// Section names the pixel accepts: lowercase words, so a crafted URL can't
// put free text into the count.
const SECTION = /^[a-z0-9-]{1,40}$/;

/**
 * The counting pixel: a plain count of the page that loaded it. With
 * ?sec=<name> it sits lazily in a section of the page, so the browser loads
 * it only when the section comes near the screen: "web_section", the same
 * plain count (page, section, link tag, fixed id), nothing about the visitor.
 */
function pixel(req, env, ctx, url) {
  if (req.method === "GET" && isPerson(req)) {
    let page = "";
    try {
      const r = new URL(req.headers.get("referer") || "");
      if (r.hostname === url.hostname) page = r.pathname.slice(0, 100);
    } catch {}
    const sec = url.searchParams.get("sec");
    if (page && sec !== null) {
      if (SECTION.test(sec)) {
        const s = new URL(req.headers.get("referer")).searchParams.get("s") || "";
        ctx.waitUntil(
          tally(
            env,
            "web_section",
            { $pathname: page, section: sec, ...(s ? { link_tag: s.slice(0, 100) } : {}) },
            "sokki-website",
          ).catch(() => {}),
        );
      }
    } else if (page) {
      const s = new URL(req.headers.get("referer")).searchParams.get("s") || "";
      ctx.waitUntil(
        tally(
          env,
          "web_render",
          {
            $pathname: page,
            ...(s ? { link_tag: s.slice(0, 100) } : {}),
            ...(url.searchParams.get("e") === "1" ? { entry: true } : {}),
          },
          "sokki-website",
        ).catch(() => {}),
      );
    }
  }
  return new Response(GIF, { headers: { "content-type": "image/gif", "cache-control": "no-store" } });
}

/** Counting runs after the answer and can never break the page. */
function countLater(ctx, req, env, url, event) {
  try {
    if (isPerson(req)) ctx.waitUntil(count(req, env, url, event).catch(() => {}));
  } catch (e) {
    console.log("count failed", String(e));
  }
}

/** A real page load by a browser: GET, not a prefetch, not a bot. */
function isPerson(req) {
  if (req.method !== "GET") return false;
  const purpose = req.headers.get("sec-purpose") || req.headers.get("purpose") || "";
  if (/prefetch/i.test(purpose)) return false;
  return !BOT.test(req.headers.get("user-agent") || "");
}

/**
 * A plain count of one page view or link click: the page, the referring
 * site's domain and the link's tag, under a fixed id. No IP address, no
 * number made from it or from the browser, no country, no device data
 * (§ 25 TDDDG, DSK OH Digitale Dienste Rz. 88; EDPB 2/2023 para. 55;
 * docs/research/update-count-legal-2026-12.md).
 */
async function count(req, env, url, event) {
  try {
    const tags = {};
    const clean = new URLSearchParams();
    for (const key of TAGS) {
      const value = url.searchParams.get(key);
      if (value) {
        tags[key === "s" ? "link_tag" : key] = value.slice(0, 100);
        clean.set(key, value.slice(0, 100));
      }
    }
    const query = clean.toString();
    let referringDomain = "$direct";
    let fromPath = "";
    try {
      const referrer = req.headers.get("referer");
      if (referrer) {
        const r = new URL(referrer);
        referringDomain = r.hostname;
        // A click from one sokki.org page to another: which page it came
        // from (the path only), for page-to-page counts.
        if (r.hostname === url.hostname) fromPath = r.pathname.slice(0, 100);
      }
    } catch {}
    const properties = {
      $current_url: `https://${url.host}${url.pathname}${query ? "?" + query : ""}`,
      $host: url.host,
      $pathname: url.pathname,
      $referring_domain: referringDomain,
      ...(fromPath ? { from_path: fromPath } : {}),
      $geoip_disable: true,
      $process_person_profile: false,
      $lib: "sokki-website-counter",
      ...tags,
    };
    await send(env, [{ event, distinct_id: "sokki-website", properties, timestamp: new Date().toISOString() }]);
  } catch (e) {
    console.log("count failed", String(e));
  }
}

/** New zip downloads since the last hour, from GitHub's release numbers. */
async function countDownloads(env) {
  try {
    const res = await fetch(RELEASES_API, {
      headers: { "User-Agent": "sokki-website-counter", Accept: "application/vnd.github+json" },
    });
    if (!res.ok) return console.log("github", res.status);
    let total = 0;
    for (const release of await res.json()) {
      for (const asset of release.assets || []) {
        if (asset.name.endsWith(".zip")) total += asset.download_count;
      }
    }
    const before = Number((await env.SALTS.get("zip-downloads")) || NaN);
    await env.SALTS.put("zip-downloads", String(total));
    if (!Number.isFinite(before) || total <= before) return;
    await send(env, [
      {
        event: "zip_downloads",
        distinct_id: "github-releases",
        properties: { count: total - before, total, $process_person_profile: false, $lib: "sokki-website-counter" },
        timestamp: new Date().toISOString(),
      },
    ]);
  } catch (e) {
    console.log("downloads failed", String(e));
  }
}

async function send(env, batch) {
  const res = await fetch(`${env.POSTHOG_HOST}/batch/`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ api_key: env.POSTHOG_KEY, batch }),
  });
  if (!res.ok) console.log("posthog", res.status, await res.text());
  return res.ok;
}
