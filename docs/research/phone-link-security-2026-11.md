# Phone link: security fixes before the launch (2026-11-30)

**Task:** fix the two launch-blocking findings of the read-only security
review of the phone link (26.11.2026, release manager's handover, section
26) without changing the protocol. Due 3.12., launch 8.12.

**The review's verdict, unchanged:** no hole for strangers. iroh QUIC/TLS
with pinned ed25519 keys; every request but `Pair` is answered only for
paired phones; the pairing code is 60 bits (12 of 32 characters) and
single-use; the relay sees metadata only.

## 1. HIGH: a pairing link re-paired the phone silently

**Before:** a `sokki.org/p#sokki1:<mac>:<code>` link (or `sokki://pair#…`)
opened Sokki, and `Setup` connected at once (`App.tsx`, "Opened from a
pairing link: connect right away"). Anyone who got a person to tap a link
could pair their phone with the sender's Mac; from then on new recordings
and keyboard dictation went to that Mac. Scanned and pasted codes also
connected without a question.

**Now (Robin picked "scan only", 1.12.):**

- Only a QR code scanned from the Mac's screen pairs: whoever scans it
  stands in front of that Mac. A link still opens Sokki, but on a page
  "Scan the code on your Mac"; its code is never used. Pasting a code is
  gone.
- When another Mac is paired, a scan asks "Replace <Mac>?" first, with
  "Keep <Mac>" as the way out. Nothing contacts the new Mac before
  "Replace".
- `link_pair` (phone, Rust) refuses to replace a paired Mac with a
  different one unless the page passes `replace` after that question, so a
  future page or test hook can't re-pair silently either.
- A phone pairs with one Mac; a Mac takes several phones (unchanged).

**Options not taken (canvas, 30.11.–1.12.):**

- A: links, scans and pasted codes open a page "Connect to this Mac?" with
  the code to compare. Built first, then dropped: the code check relies on
  people comparing it, and a link still could pair after one tap.
- B: the same question as a bottom sheet over the app. Same weakness as A.
- C: type four characters of the code shown on the Mac. Safe, but more
  work every time; scanning gives the same proof with less effort.
- Robin's question for later: pairing with a headless home server (no
  screen). A link or 4 typed characters can't carry the Mac's key (52
  characters), so the way there is a `sokki pair` command that prints the
  QR code in the terminal (works over SSH). Needs the phone link in the
  Linux/CLI host first, which doesn't exist yet. Not part of this change.

**Test:** `mobile/scripts/test-pair-link.sh`, headless emulator (Pixel 7
image, `-no-window`), two stand-in Macs (`meeting_mac` example). Paired
with Mac A, a link to Mac B opens the scan page; after 10 s the phone is
still paired with A and Mac B was never contacted. Scanning B's code (fed
in through a test hook, the emulator has no camera) asks "Replace?";
"Keep" keeps A; "Replace" pairs with B. Unit test
`replacing_another_mac_needs_confirmation` (phone `link.rs`).

## 2. MEDIUM: up to 1 GB buffered before the pairing check

**Before:** the Mac read every request's whole body (`read_to_end(1 GB)`)
and only then asked whether the phone was paired. A stranger could make the
Mac hold up to 1 GB per stream in memory. The listener also kept running
after the setting was switched off (it only refused requests) until the
next app start.

**Now:**

- The pairing is checked right after the header (at most 64 KB), before a
  single body byte is read. A stranger's request is answered at once, and
  the Mac sends STOP_SENDING so the phone stops uploading.
- Each request has its own body cap: `Upload` 256 MB (18 h at the phone's
  32 kbit/s, the same as live meetings), `LivePart` 64 MB, `Journal`
  32 MB, everything else 0 (`Pair` included). A larger body is refused
  with "The request is too large" and stopped.
- Switching the phone link off closes the listener at once
  (`phone_link::sync_with_settings`, from the settings command and from
  external edits of `settings_store.json`); switching it on starts it.
- Already done on 27.11. (9bf2447b): live meetings capped (4 open, 256 MB
  each, 64 MB a piece, 120 pieces a minute).

**Tests:** `crates/sokki-link`: `stranger_refused_before_any_body_is_read`
(the phone sends only an `Upload` header and never ends the stream; the
answer comes within 5 s and the Mac stops the stream; before the fix it
waited for the body), `oversize_bodies_are_rejected` (`Pair` and `Ping`
with a body, a journal day 1 byte over its cap), `body_caps`.

## Still open from the review (not in this change)

3. A paired phone can read any meeting through `Status`.
4. No limits for a stolen phone; phone uploads may be auto-mailed.
5. Keys in plain files (Mac `phone_link.json` 0644, phone `link_key.txt`,
   probably in Google backup).
6.–8. Idle shutdown of the listener, the phone's ALPN, closing connections
   when a phone is removed.

Source: release manager's handover, section 26 (security review by Fable,
26.11.2026 ~23:30).
