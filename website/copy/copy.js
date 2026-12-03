// sokki.org/copy: the "copy" buttons in Sokki's notes mail link here, with
// the text after #: "1.<s|t>.<de|en>.<gzip, base64url>"
// (crates/meeting-mail/src/copy_link.rs). The text never leaves this page.
"use strict";

const WORDS = {
  de: {
    s: "Zusammenfassung",
    t: "Transkript",
    copied: "Kopiert",
    copy: "Kopieren",
    copiedHeading: (k) => `${k} kopiert.`,
    heading: (k) => k,
    privacy:
      "Der Text steckt nur im Link aus der Mail. Er geht an keinen Server und wird nirgends gespeichert.",
    emptyHeading: "Hier ist nichts zu kopieren.",
    emptyText: "Tippe in der Mail von Sokki nochmal auf „kopieren“.",
    brokenHeading: "Der Link ist unvollständig.",
    brokenText:
      "Dein Mailprogramm hat ihn gekürzt. Das Transkript hängt der Mail auch als Textdatei an.",
    oldHeading: "Dieser Browser kann den Link nicht öffnen.",
    oldText: "Öffne ihn in einem aktuellen Safari, Chrome, Edge oder Firefox.",
    failed: "Markiert: kopiere mit ⌘C oder Strg+C.",
  },
  en: {
    s: "Summary",
    t: "Transcript",
    copied: "Copied",
    copy: "Copy",
    copiedHeading: (k) => `${k} copied.`,
    heading: (k) => k,
    privacy:
      "The text is only in the link from the mail. It goes to no server and is stored nowhere.",
    emptyHeading: "Nothing to copy here.",
    emptyText: "Tap “copy” in Sokki's mail again.",
    brokenHeading: "This link is incomplete.",
    brokenText:
      "Your mail app cut it short. The transcript is also attached to the mail as a text file.",
    oldHeading: "This browser can't open the link.",
    oldText: "Open it in a current Safari, Chrome, Edge or Firefox.",
    failed: "Selected: copy with ⌘C or Ctrl+C.",
  },
};

const $ = (s) => document.querySelector(s);
const fragment = location.hash.slice(1);
// Out of the address bar at once, so it isn't in a screenshot or a shared tab.
if (fragment) history.replaceState(null, "", location.pathname);

const parts = fragment.split(".");
const lang =
  parts[2] === "de"
    ? "de"
    : parts[2] === "en"
      ? "en"
      : (navigator.language || "").startsWith("de")
        ? "de"
        : "en";
const w = WORDS[lang];
document.documentElement.lang = lang;

function show(view) {
  document
    .querySelectorAll("[data-view]")
    .forEach((s) => (s.hidden = s.dataset.view !== view));
}

function fail(heading, text) {
  $("[data-error-heading]").textContent = heading;
  $("[data-error-text]").textContent = text;
  document.title = "Sokki";
  show("error");
}

function bytes(b64) {
  const s = atob(b64.replace(/-/g, "+").replace(/_/g, "/"));
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

async function unpack(data) {
  const stream = new Blob([bytes(data)])
    .stream()
    .pipeThrough(new DecompressionStream("gzip"));
  return new TextDecoder("utf-8", { fatal: true }).decode(
    await new Response(stream).arrayBuffer(),
  );
}

function selectText(el) {
  const range = document.createRange();
  range.selectNodeContents(el);
  const sel = getSelection();
  sel.removeAllRanges();
  sel.addRange(range);
}

async function copy(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

async function main() {
  if (
    parts.length !== 4 ||
    parts[0] !== "1" ||
    !(parts[1] in { s: 1, t: 1 }) ||
    !parts[3]
  ) {
    return fail(w.emptyHeading, w.emptyText);
  }
  if (typeof DecompressionStream === "undefined")
    return fail(w.oldHeading, w.oldText);
  let text;
  try {
    text = await unpack(parts[3]);
  } catch {
    // gzip's CRC and length catch a link cut short.
    return fail(w.brokenHeading, w.brokenText);
  }
  const kind = w[parts[1]];
  const box = $("[data-text]");
  const button = $("[data-copy]");
  const heading = $("[data-heading]");
  box.textContent = text;
  $("[data-privacy]").textContent = w.privacy;
  // The first line of a summary is the meeting's title.
  const title = text.split("\n", 1)[0].trim();
  $("[data-meta]").textContent = title.length <= 120 ? title : "";
  document.title = `${kind} · Sokki`;

  const done = (ok) => {
    if (ok) {
      heading.textContent = w.copiedHeading(kind);
      button.textContent = `✓ ${w.copied}`;
      button.dataset.done = "";
    } else {
      heading.textContent = w.heading(kind);
      button.textContent = w.copy;
      delete button.dataset.done;
    }
  };
  // Browsers that allow it copy at once (Chrome, Edge); Safari and Firefox
  // want a tap first, so the button stays.
  done(document.hasFocus() && (await copy(text)));
  show("text");
  button.addEventListener("click", async () => {
    if (await copy(text)) {
      done(true);
    } else {
      selectText(box);
      let ok = false;
      try {
        ok = document.execCommand("copy");
      } catch {}
      if (ok) done(true);
      else $("[data-privacy]").textContent = w.failed;
    }
  });
}

main();
