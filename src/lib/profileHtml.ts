import createDOMPurify from "dompurify";

/**
 * The coach's profile is free HTML written by a language model from meeting
 * transcripts (`sokki_engine::profile`). Meeting text is untrusted: anyone
 * in a call can try to steer the model. So the fragment is cleaned twice,
 * in Rust before it is stored (ammonia) and here before it is shown
 * (DOMPurify), and it is shown in a shadow root, without JavaScript:
 *
 * - no scripts, event handlers, frames, forms, images, media, `<use>`,
 *   `<foreignObject>` or SVG animation;
 * - no `href`/`src` at all: the only links are `<a data-cite="ID@MM:SS">`,
 *   which the page opens itself (the meeting at that time);
 * - CSS without `url()`, `@import`, `@font-face` or escapes, so nothing is
 *   loaded from anywhere, and without `:host`, so it can't move or grow
 *   its own box over the app.
 */

const FORBID_TAGS = [
  "script",
  "iframe",
  "frame",
  "frameset",
  "object",
  "embed",
  "applet",
  "form",
  "input",
  "button",
  "textarea",
  "select",
  "option",
  "img",
  "image",
  "picture",
  "source",
  "video",
  "audio",
  "track",
  "canvas",
  "link",
  "meta",
  "base",
  "use",
  "foreignObject",
  "animate",
  "animateMotion",
  "animateTransform",
  "set",
  "feImage",
  "template",
  "noscript",
  "math",
  "portal",
  "slot",
  "dialog",
];

const FORBID_ATTR = [
  "href",
  "xlink:href",
  "src",
  "srcset",
  "action",
  "formaction",
  "background",
  "poster",
  "ping",
  "target",
  "srcdoc",
  "usemap",
  "manifest",
  "codebase",
  "is",
  "autofocus",
  "tabindex",
  "contenteditable",
  "popover",
];

function unescapeCss(css: string): string {
  return css.replace(
    /\\(?:([0-9a-fA-F]{1,6})\s?|(.))/gs,
    (_m, hex: string | undefined, ch: string | undefined) => {
      if (hex) {
        const c = String.fromCodePoint(parseInt(hex, 16) || 0x20);
        return c === "\\" ? "" : c;
      }
      return ch === "\\" ? "" : (ch ?? "");
    },
  );
}

/** CSS without anything that loads or runs; "" when something slipped
 * past the rules (as `sokki_engine::profile::clean_css`). */
export function cleanCss(css: string): string {
  let s = unescapeCss(css);
  s = s.replace(/@(import|namespace|charset)[^;{}]*;?/gi, "");
  s = s.replace(/@font-face\s*\{[^}]*\}?/gi, "");
  s = s.replace(
    /\b(url|image-set|-webkit-image-set|image|cross-fade|element|expression|src|paint)\s*\(((?:"[^"]*"|'[^']*'|[^)"'])*)\)?/gi,
    (m, fn: string, arg: string) =>
      fn.toLowerCase() === "url" &&
      arg.trim().replace(/^["']/, "").startsWith("#")
        ? m
        : "none",
  );
  s = s.replace(/(-moz-binding|behavior)\s*:/gi, "x-blocked:");
  // The fragment may not style its own box: an inner `:host { … !important }`
  // beats the page's styles and could cover the whole window.
  s = s.replace(/:host(-context)?/gi, ":not(*)");
  const lower = s.toLowerCase();
  const badUrl = [...lower.matchAll(/url\(/g)].some(
    (m) =>
      !lower
        .slice((m.index ?? 0) + 4)
        .replace(/^["' ]+/, "")
        .startsWith("#"),
  );
  if (
    badUrl ||
    lower.includes("@import") ||
    lower.includes("javascript:") ||
    lower.includes("\\")
  )
    return "";
  return s;
}

let purify: ReturnType<typeof createDOMPurify> | null = null;

function instance() {
  if (purify) return purify;
  const p = createDOMPurify(window);
  p.addHook("uponSanitizeElement", (node, data) => {
    if (data.tagName === "style" && node.textContent !== null) {
      node.textContent = cleanCss(node.textContent).replace(/</g, "");
    }
  });
  p.addHook("uponSanitizeAttribute", (_node, data) => {
    const v = data.attrValue ?? "";
    const lower = v.toLowerCase();
    if (data.attrName === "style") {
      data.attrValue = cleanCss(v);
      if (!data.attrValue.trim()) data.keepAttr = false;
    } else if (lower.includes("javascript:")) {
      data.keepAttr = false;
    } else if (lower.includes("url(")) {
      const inner = lower.split("url(")[1]?.replace(/^["' ]+/, "") ?? "";
      if (!inner.startsWith("#")) data.keepAttr = false;
    }
  });
  p.addHook("afterSanitizeAttributes", (node) => {
    // A citation is a link the page opens: reachable by keyboard.
    if (node instanceof Element && node.hasAttribute("data-cite")) {
      if (node.tagName.toLowerCase() === "a") {
        node.setAttribute("role", "link");
        node.setAttribute("tabindex", "0");
      } else {
        node.removeAttribute("data-cite");
      }
    }
  });
  purify = p;
  return p;
}

/** The fragment as it may be shown: see the module comment. */
export function sanitizeProfile(html: string): string {
  return instance().sanitize(html, {
    USE_PROFILES: { html: true, svg: true },
    ADD_TAGS: ["style"],
    FORBID_TAGS,
    FORBID_ATTR,
    ALLOW_DATA_ATTR: true,
    ALLOW_ARIA_ATTR: true,
    ALLOW_UNKNOWN_PROTOCOLS: false,
    FORCE_BODY: true,
    RETURN_TRUSTED_TYPE: false,
  }) as string;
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
