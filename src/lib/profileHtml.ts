/**
 * The coach's profile is HTML written by a language model from meeting
 * transcripts (`sokki_engine::profile`). Since 2 Dec 2026 the model may lay
 * it out freely (Robin: "erlaub bitte erstmal alles"): scripts, CDN
 * libraries, web fonts, a whole document. Nothing is cleaned.
 *
 * Two boundaries, both in front of anything the model wrote:
 *
 * - The frame: an `<iframe srcdoc>` sandboxed with `allow-scripts` only
 *   (no `allow-same-origin`, no popups, no forms, no top navigation). Its
 *   page has an opaque origin and can't reach Sokki's window, Tauri's IPC,
 *   storage or cookies.
 * - Nothing leaves the Mac (release manager, 3 Dec 2026): the page's first
 *   element is a Content-Security-Policy that lets scripts, styles and
 *   fonts come only from three CDNs and Google Fonts, and allows no
 *   requests, images, frames or forms to anywhere else. A later policy
 *   (the model's own `<meta>`) can only narrow it: every policy applies.
 *   Navigating the frame (a link, `location`, a meta refresh) is checked
 *   against the app's own `frame-src 'none'` (index.html), so it can't
 *   carry data out either.
 *
 * It talks to the app only through the bridge below, and the app accepts
 * exactly four messages from that one frame: a citation click, its height,
 * a "read more" link click (`data-link`) and an "ask Claude/ChatGPT" chip
 * click (`data-ask` with `data-q`; 6 Dec 2026). The last two only ask: the
 * app checks them again in Rust (`coach_open_link`: Wikipedia and two
 * official sites only; `coach_ask`: a new chat with the question) and
 * opens the browser or chat app itself, so the frame still can't navigate
 * or open anything. Tested against an attack page in Chromium, WebKit and
 * the real app (tests/coach-profile.spec.ts,
 * scripts/night/test-profile-sandbox.sh).
 */

/** The sandbox: scripts, nothing else. Popups were dropped on 3 Dec 2026:
 * one opened with data in its URL is a way out. */
export const PROFILE_SANDBOX = "allow-scripts";

/** Where the page may load from: three CDNs for scripts and styles, Google
 * Fonts, and nothing to send anything anywhere. */
export const PROFILE_CSP = [
  "default-src 'none'",
  "script-src 'unsafe-inline' 'unsafe-eval' https://cdn.jsdelivr.net https://cdnjs.cloudflare.com https://unpkg.com",
  "style-src 'unsafe-inline' https://fonts.googleapis.com https://cdn.jsdelivr.net https://cdnjs.cloudflare.com https://unpkg.com",
  "font-src https://fonts.gstatic.com https://cdn.jsdelivr.net https://cdnjs.cloudflare.com https://unpkg.com data:",
  "img-src data: blob:",
  "media-src data: blob:",
  "connect-src 'none'",
  "form-action 'none'",
  "frame-src 'none'",
  "child-src 'none'",
  "worker-src 'none'",
  "object-src 'none'",
  "manifest-src 'none'",
  "base-uri 'none'",
].join("; ");

/** The profile's theme variables (the prompt names them) and the app's
 * CSS variable each one takes its value from. Colours are resolved to
 * plain `rgb()` so the page can mix them as it likes. */
const COLOR_VARS: [string, string][] = [
  ["--sk-text", "--color-text"],
  ["--sk-muted", "--color-ink-2"],
  ["--sk-faint", "--color-ink-3"],
  ["--sk-line", "--color-line"],
  ["--sk-line-strong", "--color-line-strong"],
  ["--sk-card", "--vb-card"],
  ["--sk-wash", "--color-wash"],
  ["--sk-bg", "--color-background"],
  ["--sk-accent", "--color-logo-primary"],
  ["--sk-accent-ink", "--color-accent-ink"],
  ["--sk-accent-wash", "--vb-accent-wash"],
  ["--sk-good", "--color-moss"],
  ["--sk-good-wash", "--color-moss-wash"],
  ["--sk-warn", "--color-warning"],
  ["--sk-warn-wash", "--color-warning-wash"],
  ["--sk-bad", "--color-error"],
  ["--sk-bad-wash", "--color-error-wash"],
];

/** Fonts, sizes and radii, as the app's `@theme` sets them (App.css). */
const FIXED_VARS: [string, string][] = [
  [
    "--sk-font",
    'system-ui, -apple-system, "Segoe UI Variable Text", "Segoe UI", Roboto, "Noto Sans", sans-serif',
  ],
  [
    "--sk-font-display",
    'ui-rounded, "SF Pro Rounded", system-ui, -apple-system, "Segoe UI Variable Display", "Segoe UI", sans-serif',
  ],
  ["--sk-size-title", "26px"],
  ["--sk-size-body", "15px"],
  ["--sk-size-small", "13px"],
  ["--sk-size-label", "12px"],
  ["--sk-size-tag", "11px"],
  ["--sk-radius-panel", "16px"],
  ["--sk-radius-card", "12px"],
  ["--sk-radius-control", "10px"],
  ["--sk-radius-chip", "6px"],
];

/** "dark" or "light", as the app shows now. */
export function currentTheme(): "dark" | "light" {
  return document.documentElement.dataset.theme === "light" ? "light" : "dark";
}

/** The `:root` rule the profile's page gets: the app's colours as they are
 * now (resolved), its fonts, sizes and radii. */
export function themeCss(): string {
  const probe = document.createElement("span");
  probe.style.display = "none";
  document.body.appendChild(probe);
  const lines: string[] = [];
  for (const [name, from] of COLOR_VARS) {
    probe.style.color = `var(${from})`;
    const v = getComputedStyle(probe).color;
    if (v) lines.push(`${name}: ${v};`);
  }
  probe.remove();
  for (const [name, v] of FIXED_VARS) lines.push(`${name}: ${v};`);
  return `:root { color-scheme: ${currentTheme()}; ${lines.join(" ")} }`;
}

/** Defaults under the model's own CSS (`:where` keeps them weakest). */
const BASE = `
:where(html, body) { margin: 0; padding: 0; background: transparent; }
:where(body) { color: var(--sk-text); font-family: var(--sk-font);
  font-size: 14px; line-height: 1.55; -webkit-font-smoothing: antialiased;
  overflow: hidden; }
:where(*) { box-sizing: border-box; }
:where(h1, h2, h3, h4) { font-weight: 650; line-height: 1.25; margin: 1.4em 0 .5em; }
:where(h2) { font-size: 18px; } :where(h3) { font-size: 13px; color: var(--sk-muted); }
:where(p) { margin: .5em 0; }
:where(div, section, article, li, td, body) > :where(:first-child) { margin-top: 0; }
:where(div, section, article, li, td) > :where(:last-child) { margin-bottom: 0; }
:where(img, svg, canvas, video) { max-width: 100%; }
a[data-cite] { color: inherit; cursor: pointer; text-decoration: none;
  border-bottom: 1px solid color-mix(in srgb, var(--sk-accent) 45%, transparent); }
a[data-cite]:hover, a[data-cite]:focus-visible { outline: none;
  background: color-mix(in srgb, var(--sk-accent) 12%, transparent); }
a[data-cite][data-label]::after { content: " · " attr(data-label); font-size: 11px;
  color: var(--sk-accent-ink); white-space: nowrap; }
[data-unverified] { color: var(--sk-faint); text-decoration: line-through; }
a[data-link], a[data-ask] { cursor: pointer; }
:where(a[data-link]) { color: var(--sk-accent-ink); text-decoration: none;
  border-bottom: 1px solid color-mix(in srgb, var(--sk-accent) 35%, transparent); }
:where(a[data-link]:hover) { border-bottom-color: var(--sk-accent); }
:where(a[data-ask]) { display: inline-block; font-size: 12px; line-height: 18px;
  padding: 1px 8px; margin: 0 2px; border-radius: var(--sk-radius-chip);
  border: 1px solid var(--sk-line-strong); color: var(--sk-accent-ink);
  text-decoration: none; white-space: nowrap; }
:where(a[data-ask]:hover) { background: var(--sk-wash); }
a[data-link]:focus-visible, a[data-ask]:focus-visible { outline: 2px solid var(--sk-accent); outline-offset: 1px; }
`;

/** Runs first in the profile's page: sends citation clicks and the height
 * to the app, takes theme updates from it. It runs in the page's opaque
 * origin, so it can do nothing the page itself couldn't. */
function bridge(theme: string, unverifiedTitle: string): string {
  return `(function () {
  var P = window.parent, R = document.documentElement;
  R.setAttribute("data-theme", ${JSON.stringify(theme)});
  // Link hints that open a connection or a DNS lookup (WebKit resolves a
  // preconnect's host even under the CSP, KNOWN_ISSUES CO13): taken out as
  // soon as a script adds one. The lookup may already have started; this
  // only stops a page from making many.
  var HINT = /(^|\\s)(preconnect|dns-prefetch|prerender|preload|prefetch|modulepreload)(\\s|$)/i;
  function dropHint(n) {
    if (n && n.nodeName === "LINK" && HINT.test(n.getAttribute("rel") || "")) n.remove();
    if (n && n.querySelectorAll) {
      var ls = n.querySelectorAll("link[rel]");
      for (var i = 0; i < ls.length; i++) dropHint(ls[i]);
    }
  }
  // A script that builds a link can't give it such a rel at all: the
  // lookup starts when the rel is set or the link inserted, before the
  // observer below can see it. (HTML parsed from a string, e.g. innerHTML,
  // still gets past; the observer removes it after.)
  try {
    var relDesc = Object.getOwnPropertyDescriptor(HTMLLinkElement.prototype, "rel");
    Object.defineProperty(HTMLLinkElement.prototype, "rel", {
      configurable: false,
      get: function () { return relDesc.get.call(this); },
      set: function (v) { if (!HINT.test(String(v))) relDesc.set.call(this, v); },
    });
    var setAttr = Element.prototype.setAttribute;
    Object.defineProperty(Element.prototype, "setAttribute", {
      configurable: false, writable: false,
      value: function (name, v) {
        if (this instanceof HTMLLinkElement && String(name).toLowerCase() === "rel" && HINT.test(String(v))) return;
        return setAttr.call(this, name, v);
      },
    });
    var setAttrNS = Element.prototype.setAttributeNS;
    Object.defineProperty(Element.prototype, "setAttributeNS", {
      configurable: false, writable: false,
      value: function (ns, name, v) {
        if (this instanceof HTMLLinkElement && String(name).toLowerCase() === "rel" && HINT.test(String(v))) return;
        return setAttrNS.call(this, ns, name, v);
      },
    });
    var relList = Object.getOwnPropertyDescriptor(HTMLLinkElement.prototype, "relList");
    Object.defineProperty(HTMLLinkElement.prototype, "relList", {
      configurable: false,
      get: function () {
        var l = relList.get.call(this), add = l.add, replace = l.replace;
        l.add = function () { for (var i = 0; i < arguments.length; i++) if (HINT.test(arguments[i])) return; return add.apply(l, arguments); };
        l.replace = function (a, b) { if (HINT.test(b)) return false; return replace.call(l, a, b); };
        l.toggle = function (t) { if (HINT.test(t)) return false; return DOMTokenList.prototype.toggle.apply(l, arguments); };
        return l;
      },
    });
  } catch (e) {}
  try {
    new MutationObserver(function (ms) {
      for (var i = 0; i < ms.length; i++) {
        if (ms[i].type === "attributes") dropHint(ms[i].target);
        else for (var j = 0; j < ms[i].addedNodes.length; j++) dropHint(ms[i].addedNodes[j]);
      }
    }).observe(R, { childList: true, subtree: true, attributes: true, attributeFilter: ["rel"] });
  } catch (e) {}
  // WebRTC isn't covered by CSP (its STUN lookups could carry data out):
  // gone before the model's scripts run.
  ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel", "RTCIceCandidate", "RTCSessionDescription"].forEach(function (k) {
    try { Object.defineProperty(window, k, { value: undefined, writable: false, configurable: false }); } catch (e) {}
  });
  function send(m) { try { P.postMessage(m, "*"); } catch (e) {} }
  function cite(e) {
    var t = e.target;
    // A link the model added goes nowhere: the frame may not navigate
    // (a blocked navigation would replace the profile with an error page).
    var l = t && t.closest ? t.closest("a[href]") : null;
    if (l && !l.hasAttribute("data-cite") && e.type === "click") {
      var h = l.getAttribute("href") || "";
      if (h.charAt(0) !== "#") e.preventDefault();
    }
    var a = t && t.closest ? t.closest("[data-cite], a[data-link], a[data-ask]") : null;
    if (!a) return;
    if (e.type === "keydown" && e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    if (a.hasAttribute("data-cite")) {
      send({ type: "sokki-cite", cite: String(a.getAttribute("data-cite") || "") });
    } else if (a.hasAttribute("data-link")) {
      // Only asks: the app checks the address and opens the browser.
      send({ type: "sokki-link", url: String(a.getAttribute("data-link") || "") });
    } else {
      send({ type: "sokki-ask", chat: String(a.getAttribute("data-ask") || ""), q: String(a.getAttribute("data-q") || "") });
    }
  }
  document.addEventListener("click", cite, true);
  document.addEventListener("keydown", cite, true);
  document.addEventListener("submit", function (e) { e.preventDefault(); }, true);
  var last = -1;
  function height() {
    var b = document.body; if (!b) return;
    var h = Math.ceil(Math.max(b.scrollHeight, b.getBoundingClientRect().height));
    if (Math.abs(h - last) > 1) { last = h; send({ type: "sokki-height", height: h }); }
  }
  function mark() {
    var cs = document.querySelectorAll("a[data-cite], a[data-link], a[data-ask]");
    for (var i = 0; i < cs.length; i++) {
      if (!cs[i].hasAttribute("href")) { cs[i].setAttribute("role", cs[i].hasAttribute("data-ask") ? "button" : "link"); cs[i].setAttribute("tabindex", "0"); }
      if (cs[i].hasAttribute("data-ask") && !cs[i].hasAttribute("title")) cs[i].setAttribute("title", cs[i].getAttribute("data-q") || "");
      if (cs[i].hasAttribute("data-link") && !cs[i].hasAttribute("title")) cs[i].setAttribute("title", cs[i].getAttribute("data-link") || "");
    }
    var us = document.querySelectorAll("[data-unverified]");
    for (var j = 0; j < us.length; j++) us[j].setAttribute("title", ${JSON.stringify(unverifiedTitle)});
    height();
  }
  window.addEventListener("message", function (e) {
    if (e.source !== P) return;
    var d = e.data;
    if (!d || d.type !== "sokki-theme" || typeof d.css !== "string") return;
    var s = document.getElementById("sokki-theme");
    if (s) s.textContent = d.css;
    R.setAttribute("data-theme", d.theme === "light" ? "light" : "dark");
    try { window.dispatchEvent(new CustomEvent("sokki-theme", { detail: { theme: d.theme } })); } catch (e2) {}
    height();
  });
  document.addEventListener("DOMContentLoaded", function () {
    mark();
    try { new ResizeObserver(height).observe(document.body); } catch (e) {}
    try { new MutationObserver(mark).observe(document.body, { childList: true, subtree: true }); } catch (e) {}
  });
  window.addEventListener("load", height);
  setInterval(height, 1000);
})();`;
}

/** What comes first in the page, before anything of the model's: the
 * policy, then the theme, base styles and bridge. */
function head(theme: string, css: string, unverifiedTitle: string): string {
  // "</" can't end the script or style early: the values are ours, but
  // keep them inert anyway.
  const safe = (s: string) => s.replace(/<\//g, "<\\/");
  return (
    `<meta http-equiv="Content-Security-Policy" content="${PROFILE_CSP}">` +
    `<meta http-equiv="x-dns-prefetch-control" content="off">` +
    `<meta charset="utf-8"><meta name="viewport" content="width=device-width">` +
    `<style id="sokki-theme">${safe(css)}</style>` +
    `<style id="sokki-base">${BASE}</style>` +
    `<script>${safe(bridge(theme, unverifiedTitle))}</script>`
  );
}

/** The page the frame shows: ours first, then the model's HTML (a
 * fragment or a whole document) as it wrote it. Ours goes before the
 * model's `<html>` and `<head>`: the parser opens the head for it, and the
 * model's tags join that same head and root, so nothing of the model's can
 * run or load before the policy. */
export function profileDocument(
  html: string,
  opts: { theme: "dark" | "light"; css: string; unverifiedTitle: string },
): string {
  const ours = head(opts.theme, opts.css, opts.unverifiedTitle);
  const rest = dropLinkHints(
    html.replace(/^\s*(<!--[\s\S]*?-->\s*)*<!doctype[^>]*>/i, ""),
  );
  const doc = /<html[\s>]|<body[\s>]/i.test(rest);
  return `<!DOCTYPE html>${ours}${doc ? rest : `<body>${rest}</body>`}`;
}

/** `<link>` hints that open a connection or a DNS lookup, out of the
 * model's HTML (scripts left alone), as `profile::drop_link_hints` does
 * before storing; for profiles stored before 3 Dec 2026. */
export function dropLinkHints(html: string): string {
  const hint =
    /<link\b[^>]*\brel\s*=\s*("[^"]*\b(preconnect|dns-prefetch|prerender|preload|prefetch|modulepreload)\b[^"]*"|'[^']*\b(preconnect|dns-prefetch|prerender|preload|prefetch|modulepreload)\b[^']*'|(preconnect|dns-prefetch|prerender|preload|prefetch|modulepreload)\b)[^>]*>/gi;
  return html
    .split(/(<script\b[\s\S]*?<\/script\s*>)/i)
    .map((part, i) => (i % 2 ? part : part.replace(hint, "")))
    .join("");
}

/** The chats a page's chips may open (`coach_ask`). */
export const ASK_CHATS = ["claude", "chatgpt"] as const;

/** A message from the profile's frame, if it is one the app accepts. Links
 * and questions are only passed on: Rust checks them again before it opens
 * anything (`coach_open_link`, `coach_ask`). */
export function profileMessage(
  data: unknown,
):
  | { type: "cite"; meetingId: string; atMs: number }
  | { type: "height"; height: number }
  | { type: "link"; url: string }
  | { type: "ask"; chat: (typeof ASK_CHATS)[number]; question: string }
  | null {
  if (!data || typeof data !== "object") return null;
  const d = data as Record<string, unknown>;
  if (
    d.type === "sokki-link" &&
    typeof d.url === "string" &&
    d.url.length < 500 &&
    d.url.startsWith("https://")
  ) {
    return { type: "link", url: d.url };
  }
  if (
    d.type === "sokki-ask" &&
    typeof d.q === "string" &&
    d.q.trim().length > 0 &&
    d.q.length <= 2000 &&
    (ASK_CHATS as readonly unknown[]).includes(d.chat)
  ) {
    return {
      type: "ask",
      chat: d.chat as (typeof ASK_CHATS)[number],
      question: d.q.trim(),
    };
  }
  if (
    d.type === "sokki-cite" &&
    typeof d.cite === "string" &&
    d.cite.length < 300
  ) {
    const c = parseCite(d.cite);
    return c ? { type: "cite", ...c } : null;
  }
  if (
    d.type === "sokki-height" &&
    typeof d.height === "number" &&
    Number.isFinite(d.height)
  ) {
    // A page can claim any height; it only makes the frame taller.
    return { type: "height", height: Math.max(40, Math.min(20_000, d.height)) };
  }
  return null;
}

/** `ID@MM:SS` (or `ID@H:MM:SS`): the meeting and the time in ms. */
export function parseCite(
  cite: string,
): { meetingId: string; atMs: number } | null {
  const k = cite.lastIndexOf("@");
  if (k <= 0) return null;
  const parts = cite
    .slice(k + 1)
    .split(":")
    .map((p) => Number(p.trim()));
  if (parts.some((p) => !Number.isFinite(p))) return null;
  const secs =
    parts.length === 2
      ? parts[0] * 60 + parts[1]
      : parts.length === 3
        ? parts[0] * 3600 + parts[1] * 60 + parts[2]
        : NaN;
  if (!Number.isFinite(secs)) return null;
  return { meetingId: cite.slice(0, k).trim(), atMs: secs * 1000 };
}
