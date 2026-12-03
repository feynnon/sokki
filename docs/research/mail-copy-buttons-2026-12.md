# Research: copy buttons in the notes mail (3 Dec 2026)

**Task (Robin, 3 Dec 2026):** "In den Mail summaries die wir verschicken: Können wir in die Mails
buttons reinmachen, die mit einem klick die summary oder transcript kopieren?" Find what works in
which mail app, keep the meeting text out of every server log, analytics and third party, build
the best path, test it.

## Result

**A button in the mail can't copy by itself.** Gmail, Apple Mail and Outlook run no JavaScript in
a mail, so no clipboard call. AMP for Email is Gmail only and needs registration **per sender
address** with Google, and Google forbids third parties (users) authoring the mails; Sokki sends
from every user's own mailbox, so AMP is out.

**Built: a link that carries the text after `#`.** Each button links to
`https://sokki.org/copy/#1.<s|t>.<de|en>.<data>`, `data` = the UTF-8 text, gzipped, base64url.
- The fragment is never part of an HTTP request (RFC 3986 §3.5; RFC 9112 §3.2: the request
  target is path and query only) and never in a `Referer` (RFC 9110 §10.1.3). So GitHub Pages,
  Cloudflare and the counter Worker (`website-counter/`, it records `url.pathname` only) never
  see it. The existing pairing page `/p/` uses the same pattern.
- The page (`website/copy/`) reads the fragment, removes it from the address bar
  (`history.replaceState`), unpacks it with `DecompressionStream("gzip")`, copies it at once where
  the browser allows (Chrome, Edge: focused page), else shows it with one "Kopieren" tap (Safari
  and Firefox need a user gesture for `navigator.clipboard.writeText`, MDN). It falls back to
  selecting the text and `execCommand("copy")`.
- **Nothing can leave the page:** a meta CSP `default-src 'none'; script-src 'self';
  connect-src 'none'; …` blocks any injected script (e.g. Cloudflare Web Analytics' automatic
  beacon from static.cloudflareinsights.com, which Cloudflare can inject into proxied HTML) and
  every fetch/beacon, also to `/cdn-cgi/rum`. Checked 3 Dec 2026: sokki.org's HTML has no beacon
  today; the CSP keeps it so if one is switched on later. `referrer: no-referrer`, `noindex`,
  `/copy/` disallowed in robots.txt. Cloudflare's NEL header (`success_fraction 0`) reports only
  failed requests, and Reporting API URLs drop the fragment.
- Gzip, not raw deflate: its CRC and length make a link that a mail app cut short fail, and the
  page says "Der Link ist unvollständig" instead of copying half a transcript.
- **One known path for the text to a third party:** Gmail web wraps links in a
  `google.com/url?q=<link>` redirect and Outlook's Safe Links in a safelinks redirect; the whole
  link, fragment included, goes through it on click. That is the company already holding the
  mail, so nothing new is exposed. Written in the privacy page's website section.

**Sizes (58 of Robin's real meetings, numbers only, 3 Dec 2026):**

| | p10 | p50 | p90 | max |
|---|---|---|---|---|
| Meeting length (min) | 1 | 7 | 45 | 126 |
| Summary link (chars) | 215 | 727 | 1,382 | 2,339 |
| Transcript text (bytes) | 255 | 4,973 | 43,152 | 108,207 |
| Transcript link (chars) | 267 | 2,856 | 19,956 | 46,494 |

Text compresses to about 43 % before base64. Every summary fits even old Outlook's 2,084-character
limit; transcripts fit 8,192 up to ~15 minutes, 32,000 up to ~46 minutes, all 58 under 48,000.

**Limits by client:**
- Classic Outlook for Windows cut hyperlinks at 2,084 characters until build 16116 (2023), 8,192
  since (Microsoft known issue; Neowin, 4 Apr 2023). Longer transcript links break there; the page
  then says the link is incomplete and the attached file still works (KNOWN_ISSUES).
- Gmail: no published href limit; the 102 KB clip counts the links, so `notes_html` keeps the
  transcript button only while the mail stays under `MAX_BYTES` and caps a link at 60,000
  (`copy_link::MAX_LINK`). `google.com/url?q=` answered 200 for a 47,000-character link (curl,
  3 Dec 2026).
- Apple Mail as sender: text only (`notes-mail-design-2026-11.md`), so no buttons on that path.
  Long links in the text part would be ugly; left out.

**Other candidates, dropped:**
- `sokki://copy/<meeting>/summary` deep link: works only for the sender with Sokki on that Mac, not
  for participants; the sender has the note in Sokki anyway.
- Transcript only as attachment + "select all": already there (`mail_transcript`); opening an
  attachment and selecting is more than one tap. The attachment stays as the fallback.
- An encrypted upload (`notes-mail-design-2026-11.md`, share link sketch) would lift the length
  limit, but stores the text (encrypted) on a server: a separate decision, not needed for 58/58
  real meetings.
- `mailto:` / `sms:` can't write the clipboard.

**Design.** Two quiet buttons under the tasks, before "Das Transkript hängt als Textdatei an":
"Zusammenfassung kopieren" and "Transkript kopieren" (EN: "Copy summary", "Copy transcript"),
13 px semibold ink on the card, 1 px edge, 8 px radius, dark-mode colours, each its own
left-aligned table so they wrap on a phone. One version, not four: the brief asked for a
before/after of the existing mail. The summary copy is the title, then the summary as in the
mail's text part (with the Sokki line, as the mail has it); the transcript copy is the attached
file's text. The transcript button shows only when the transcript goes along anyway.

## Tests

- `cargo test` in `crates/meeting-mail`: link round trip, cut links fail, too-long texts get no
  link, buttons in the mail carry exactly the summary and the attachment's text, no transcript
  button without attachment or when the mail would clip; snapshot updated.
- `tests/copy-page.spec.ts` (Playwright, offline, the page served under its real address):
  Chromium copies on open and the clipboard holds the exact text, a link made by the Rust side
  reads back, the address bar is cleared, only the page's own files load, an injected beacon
  script and fetch are blocked, a cut link says so, a 1,200-turn transcript copies whole; WebKit
  copies after one tap.

## Sources

- AMP for Email registration, per sender address: https://developers.google.com/workspace/gmail/ampemail/register
- RFC 3986 §3.5 (fragment): https://www.rfc-editor.org/rfc/rfc3986#section-3.5
- RFC 9112 §3.2 (request target): https://www.rfc-editor.org/rfc/rfc9112#section-3.2
- RFC 9110 §10.1.3 (Referer without fragment): https://www.rfc-editor.org/rfc/rfc9110#section-10.1.3
- Clipboard API, transient activation: https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API,
  https://developer.mozilla.org/en-US/docs/Web/Security/User_activation,
  https://developer.apple.com/forums/thread/772275
- Outlook link limits: https://support.microsoft.com/en-au/support/known-issues/outlook-error-cannot-send-this-item-when-replying-to-an-email,
  https://www.neowin.net/news/you-can-now-send-much-longer-links-with-microsoft-outlook-thanks-to-bug-fix/,
  https://answers.microsoft.com/en-us/outlook_com/forum/all/safelinks-are-truncated-after-2048-characters-in/cfb07d34-f8d8-4a09-8e00-f0ee7fa05518
- Cloudflare Web Analytics automatic setup: https://developers.cloudflare.com/web-analytics/get-started/,
  https://developers.cloudflare.com/speed/observatory/rum-beacon/
- Reporting API drops the fragment: https://w3c.github.io/reporting/network-reporting
- Gmail click-time link protection: https://support.google.com/mail/answer/10173182
