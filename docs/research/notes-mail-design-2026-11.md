# Research: a nicer notes mail (30 Nov 2026)

**Task (Robin, 30 Nov 2026):** design nicer-looking mails for Sokki. They must look good in most
mail clients and still work for people who block a lot: no remote images, no CSS, plain-text
readers, dark mode, Outlook. A colleague suggested MJML (https://mjml.io). Later the same day
Robin added: the mail should carry the transcript, quote and timestamp features Sokki has inside
the app, and the shareable link to the notes is worth another look.

## Which mails Sokki sends

- **Today: one.** The notes mail to everyone who spoke (`crates/meeting-mail/src/compose.rs`,
  `src-tauri/src/meeting/mail.rs`): plain text, summary, decisions, tasks, the Sokki line, "reply
  stop", the transcript as an attached `.txt`. Sent through Gmail (`gmail.send`, raw RFC 2822,
  `gmail.rs::rfc2822`) or Apple Mail (AppleScript).
- **Dropped:** the mail before a meeting (Robin, 25 Nov 2026, "too spammy"; `MEETINGS.md`).
- **Planned, changes the notes mail:** the opt-out link `sokki.org/stop/<token>` and
  `List-Unsubscribe` headers (`notes-mail-opt-out-2026-11.md`).
- **Not Sokki's:** the supporter licence order mail comes from Polar
  (`supporter-licence-2026-11.md`).

## Result

**Apple Mail can only send text.** Mail's scripting dictionary marks `html content` "Does nothing
at all (deprecated)" (`/System/Applications/Mail.app/Contents/Resources/Mail.sdef`, read on
macOS 26, 30 Nov 2026). So the HTML mail is for the Gmail path; the Apple Mail path keeps sending
the text part. The text part therefore has to be as good as the HTML.

**Recommended build: hand-written table HTML in Rust, no MJML at runtime.** One single-column
mail needs very little Outlook work. MJML 5.4.1 output of the same mail is 6.6 KB, 4.9 KB
minified (measured 30 Nov 2026), so either way the size is far below Gmail's clip. If the
template grows, compile it with MJML at development time and check the HTML in as a snapshot;
fill it from Rust with escaping (askama or minijinja). `mrml` only pays off if templates must
change at runtime.

| Way | For | Against |
|---|---|---|
| MJML (npm) at build time | real MJML output, Outlook ghost tables for free | Node in the build; bullets vary, so loops or partials anyway |
| `mrml` crate 7.0.0 (25 Nov 2026, MIT, no JS, no network) | one toolchain, render at runtime | may lag MJML; binary size not measured |
| Hand-written tables | smallest, full control, no dependency | we keep the Outlook fixes ourselves |

**The SokkiMark without an image.** Gmail strips inline `<svg>`, and rewrites `data:` URLs; Outlook
for Windows shows neither. A CID PNG works but may show as an attachment (unverified). The designs
build the mark from seven coloured table cells: no image to block, nothing loaded, square bars in
Outlook. No remote images and no tracking pixel, ever (Apple Mail Privacy Protection preloads
remote images anyway, so pixels lie).

**Dark mode.** Apple Mail (macOS, iOS 16.1+), Outlook.com and Outlook for Mac honour
`@media (prefers-color-scheme: dark)`; Gmail strips it, its web view stays light, its apps
darken light backgrounds on their own; Outlook for Windows inverts. So: `<meta name="color-scheme"
content="light dark">`, a dark block also keyed on `[data-ogsc]`, no pure white or black, the
mark's bars in a mid grey that reads on both, and the dark band of version D needs no inverting.

**Accessibility.** `lang` on `<html>`, one `h1`, an `h2` per section, real `ul/li` (with an
`mso` margin fix), `role="presentation"` on layout tables only, text at least 4.5:1 in both modes,
body 15–16 px.

**MIME.** `multipart/mixed` › `multipart/alternative` (`text/plain`, then `text/html`) › the
transcript `.txt`. Clients show the last part they can display (RFC 2046 §5.1.4). The text part
carries the same content, headings in capitals, `•` bullets, links written out.

**Size.** Gmail clips a message whose HTML passes about 102 KB (not documented by Google; whether
it counts before or after transfer encoding is unverified, so the test measures the encoded HTML
part). Gmail also drops all `<style>` beyond 16,384 characters, and `<style>` on reply or forward,
so the important styles go inline. Flex, grid, `position`, `gap`, `box-shadow`, CSS variables and
web fonts are stripped by Gmail; Outlook for Windows has no `border-radius`, flex, grid or
`auto` margins. Layout is tables only.

**Quotes and timestamps (Robin's addition).** `meeting-core::cite::cite_note` already finds each
point's transcript lines without a model (78–79 % fully right, `summary-citations-2026-11.md`).
The mail can show the time (A–C) or the sentence, speaker and time (D) at each point. Without a
hosted page, a time can't be a link: it points into the attached transcript. The full transcript
inside the mail is no option for long meetings: a 1-hour transcript is roughly 50–80 KB of text
(estimate), close to the clip.

**The shareable link, looked at again.** On 24 Nov Robin dropped the encrypted share link ("lieber
einfach kopieren"). With the mail it would add what a mail can't do: timestamps that jump into the
transcript, the quote on hover, search. A sketch, not built:
- Sokki encrypts the note (summary, cites, transcript; no audio) on the Mac with a random key and
  uploads only the ciphertext to the existing Worker (`counter/`, R2 or KV, EU). The key goes only
  into the link's fragment (`sokki.org/n/<id>#<key>`), which browsers never send to a server.
- The page decrypts in the browser. The Worker sees no text and no names. A note expires (e.g.
  30 days) and the sender can delete it from Sokki.
- Then every time in the mail links to `…#<key>&t=12:40`.
- Costs: Cloudflare free tiers (`cloudflare-kv-usage-2026-11.md`). Open: the privacy page, how long
  notes stay, and whether people mind their words on a page (encrypted, link-only).
It fits any of the four designs; it is its own decision.

## Designs on the canvas

First round, four versions in Gmail (light), Apple Mail (dark), Outlook for Windows (no images)
and as text only, made-up people. **Robin picked B (30 Nov 2026).** Dropped:

- A · Brief (reads like a mail the sender wrote, the time grey after each point, about 4 KB):
  most personal and robust, but the tasks don't stand out.
- C · Aufgaben zuerst (a Wer · Was · Bis · Stelle table on top, about 6 KB): useful for "what
  do I do", but the summary drops to the bottom and the table gets tight on phones.
- D · Mit Zitaten (dark band, the cited sentence under each point, about 10 KB): every point
  checkable, but nearly twice as long and the most Sokki brand in a mail sent in the user's name.

Kept: B · Karte, a card on a grey ground, tasks as rows with a box and a name chip (about 7 KB).

**Second round: fonts and finish (Robin: "schönere Schrift, oder andere simple Dinge … super high
quality").** Four finishes of B on the canvas: B1 system font, B2 serif title (New York, Georgia),
B3 rounded like the app (SF Pro Rounded, the app's `--font-display`), B4 accent (blue top rule,
header with the mark, initials).

- **Fonts: only what the device has.** Gmail strips `@font-face` and web font links, Outlook for
  Windows ignores them, and the mail loads nothing remote anyway. A font stack picks the first font
  the device has. Measured 30 Nov 2026 with Playwright on macOS 26: WebKit (Apple Mail's engine)
  resolves `-apple-system`, `ui-rounded`, `ui-serif` and `ui-monospace`; Chromium resolves none of
  them, only `system-ui`, `BlinkMacSystemFont` and named fonts like Georgia. So Gmail in Chrome
  shows SF Pro (via `BlinkMacSystemFont`) and Georgia, never Rounded or New York.
- **Outlook for Windows** falls back to Times New Roman when the first font of a stack is
  missing; an `<!--[if mso]>` style block pins Segoe UI and Georgia.
- **Font names in inline styles use single quotes.** Double quotes end the `style="…"` attribute
  and drop the rest of the styles (hit in the mock-up).
- Small things that make it look finished, in all four: a preheader (the inbox preview line,
  e.g. "3 Aufgaben, 2 Entscheidungen. Launch am 8. Dezember." instead of the mail's first
  sentence); tabular figures for times (`font-variant-numeric`, ignored where unsupported); real
  dark colours, not inverted; Apple's data detectors turned off (`x-apple-data-detectors`), so
  dates and times don't turn into blue links; the mark from HTML cells, sharp on every screen;
  typographic quotes and dashes in the text part too.

**Third round (Robin, 30 Nov 2026):** keep B4's header and person badges (coloured initials), no
blue top stripe, and the whole Sokki logo (mark and name, original colours: ink bars, blue centre
bar) always at the bottom. Dropped from round two: B1 system font (too neutral), B2 serif title
(less like Sokki), B3 rounded (its pills and rounded type live on in C3), B4's blue stripe. Four
new finishes on the canvas, all built from the Sokki design system (`ds/sokki/tokens.json`):
C1 Klar (SF Pro Display title, logo centred under the card), C2 Glow (the design system's glow,
`#DCE8FF` / `#1E3A6E`, as a radial gradient top right in the card; a plain card where gradients
are stripped, e.g. Outlook for Windows), C3 Rund (header as a pill like the recording pill, SF Pro
Rounded, times as pills), C4 Signatur (logo in a grey band at the card's foot). The logo is HTML,
not an image, so it shows with images blocked.

**Fourth round (Robin, 30 Nov 2026):** C1 Klar picked. Dropped: C2 Glow (the gradient), C3 Rund
(pills, rounded type), C4 Signatur (grey band). New wishes: the logo, the mark in the header,
"Sokki" and "sokki.org" all link to `https://sokki.org`; try a dark Sokki signature on light cards
too; nicer decisions. Four versions on the canvas: D1 green check per decision, light signature
(for comparison); D2 decisions in a light-blue box with a blue left edge, a separate dark Sokki
card under the mail; D3 each decision with its cited sentence, speaker and time underneath, the
card ending in a dark band; D4 numbered decisions, a dark full-width footer. The dark signature
uses the app's dark colours (surface `#16171A`, light bars, blue `#8AB4FF` centre) in both modes.

**Picked and built (Robin, 30 Nov 2026):** D1, "good enough", and "Keine Belege in den
Nachrichten": no times and no quotes from the transcript in the mail. Dropped: D2 (decision box,
dark Sokki card), D3 (cited sentence under each decision, dark band), D4 (numbered decisions, dark
full-width footer); with them the dark signature Robin wanted to try: D1 keeps the light one.
Built as `crates/meeting-mail/src/html.rs`. Measured on the made-up test meeting: 16.7 KB of HTML
(about 22 KB base64 in the message); a meeting with 20 decisions and 30 tasks stays below the
90 KB cap, beyond it the mail goes as text only. Rendered in Chromium and WebKit (Playwright,
light, dark, 390 px phone width) before handover.

**Change after the build (Robin, 30 Nov 2026):** the mark is always the app icon, light bars on a
dark rounded square (`src-tauri/brands/sokki/src/icon.svg`: #2A2C32 → #141518, flattened to
#1F2025 because Gmail drops gradients, with its faint edge as #3A3C42), also on the light card.
Still table cells, no image.

## Sources

- MJML releases (5.4.1, 10 Sep 2026; 6.0.0-alpha.1, 9 Oct 2026): https://github.com/mjmlio/mjml/releases
- mrml 7.0.0: https://crates.io/crates/mrml, https://github.com/jdrouet/mrml
- Gmail CSS support (updated 24 Nov 2026): https://developers.google.com/workspace/gmail/design/css
- caniemail: https://www.caniemail.com/features/html-svg/, /image-base64/,
  /css-at-media-prefers-color-scheme/, /css-border-radius/, /html-lang/, /html-role/
- Litmus, dark mode (27 Feb 2025): https://www.litmus.com/blog/the-ultimate-guide-to-dark-mode-for-email-marketers
- Litmus, bulleted lists: https://www.litmus.com/blog/the-ultimate-guide-to-bulleted-lists-in-html-email
- Apple Mail Privacy Protection: https://www.apple.com/legal/privacy/data/en/mail-privacy-protection/
- RFC 2046 §5.1.4 (multipart/alternative): https://www.rfc-editor.org/rfc/rfc2046#section-5.1.4
- RFC 2387 (multipart/related): https://www.rfc-editor.org/rfc/rfc2387
- Classic Outlook supported until at least 2029: https://petri.com/microsoft-classic-outlook-for-windows-2029/
- Mail.app scripting dictionary, `html content`: Mail.sdef on this Mac, 30 Nov 2026.
