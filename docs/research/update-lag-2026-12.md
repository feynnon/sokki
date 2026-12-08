# Why Macs run different Sokki versions (update lag)

Date: 2026-12-08. Task (release manager, for Robin's question "Warum haben wir
so wildly unterschiedliche Versionen am laufen? Funktionieren unsere Updates
nicht?"): find out whether the spread of versions is by design or a failure,
with numbers. Data: PostHog EU project 367071 (`app_updated`, `app_daily`,
`app_check`, `app_problem`), GitHub release asset download counts
(v0.2.119–v0.2.134), the feed `https://sokki.org/update/latest.json`, the
local dashboard (`127.0.0.1:4711/api/data`), `src-tauri/src/auto_update.rs`
at 537b01441. Macs are named "Robin's Mac" and "outside Mac" only; no ids.

## Result

**Updates work. The spread is by design: an outside Mac installs once a day,
at the first unlock of the day, while we released 5–10 times a day.** No
failed download, install, signature or stale feed was found.

### 1. How the updater behaves (auto_update.rs)

- Checks a minute after start, then every 4 h, and downloads a newer
  release at once (signature checked by `download`). The footer then offers
  "Update now".
- Installs by itself only after the **first unlock of the day** (app start
  counts as one), and only when nothing records or is processed. Later
  releases that day wait for the button or the next day.
- Sleep/wake without restart: the install still happens, because the lock
  loop sees locked → unlocked after a wake with a password. A Mac that wakes
  **without** a lock screen never shows "locked", so it installs only at the
  next app start (or via the button). No data says how many Macs that is.
- The 4 h timer is a `tokio::time::sleep`, measured on `std::time::Instant`,
  which on macOS uses `CLOCK_UPTIME_RAW` and stops while the Mac sleeps
  (https://doc.rust-lang.org/std/time/struct.Instant.html, "Underlying
  System calls"). A laptop that sleeps checks fewer than 6 times a day. The
  unlock path fetches itself, so this doesn't delay the daily install.
- "Share usage" (Sokki verbessern) doesn't matter: the check depends only on
  the "check for updates" setting.
- Silent stuck case (not observed): if the app's folder isn't writable
  (non-admin user), `fetch` stops before downloading, so neither the daily
  install nor the button ever comes; only a log line.

### 2. What the data shows

Only two Macs send `app_daily` (consented), 26.11.–8.12.: Robin's Mac and one
outside Mac. The dashboard's "1 Mac on 0.2.132, 1 on 0.2.131" is exactly
these two.

Outside Mac, every `app_updated` (local time, CET):

| When | From → to | Releases skipped that day |
|---|---|---|
| 6.12. 00:12 | 0.2.120 → 0.2.123 | 121, 122 (5.12.) |
| 7.12. 07:47 | 0.2.123 → 0.2.124 | – |
| 8.12. 07:36 | 0.2.124 → 0.2.131 | 125–130 (7.12.) |

Every day one jump, always right after the first unlock of the day; never
stuck longer than a day. Behind by up to 7 releases / ~24 h at the end of
7.12. It checked 2–7 times a day (`count_update_check` 2, 7, 3, 6) and
reported one failed check on 0.2.131 (DNS, offline moment), no other update
problem.

Robin's Mac: 119 `app_updated` since 1.12., each 0–2 min after the release
was published (the release manager installs every release). So it always
shows the newest version and is one of the two "Macs" in the dashboard.

Update checks (`app_check`, counted by the Worker without id or version)
vs. the two consented Macs: 7–19 checks/day in total, of which Robin's Mac
~7–10 and the outside Mac 2–7. Left over: 0–5 checks a day, i.e. at most
about one more Mac without "Share usage". Its version can't be seen
(`app_check` carries no version, by design: update-count-legal-2026-12.md).

Download counts per release, v0.2.119–0.2.133 (`.app.tar.gz`):

| Asset | Downloads per release |
|---|---|
| macOS arm64 | 1–3 (median 1) |
| macOS x86_64 | 1–2 (median 1) |
| Linux x86_64 / aarch64 | 1–3 (median 1) |

Every asset, Linux ones and `PKGBUILD` included, gets about one download per
release, so ~1 is a crawler or mirror, not a Mac. Real update downloads are
0–2 arm and 0–1 Intel per release: one or two outside Macs, not "4–7".
The release scripts don't download the tarballs (`finish-release.sh` only
reads `latest.json`).

### 3. Failures checked

- Feed: `sokki.org/update/latest.json` answers `cache-control: no-store`,
  showed 0.2.134 six minutes after it was published, both platforms
  (`darwin-aarch64`, `darwin-x86_64`) point to tarballs that answer 200.
  Not stale.
- Signature / notarization: the outside Mac installed three updates; no
  `app_problem` with a signature or install error from any Mac.
- Intel: the x86_64 tarball is in every feed and downloaded each release;
  whether an Intel Mac installs it can't be seen (no consented Intel Mac).

### 4. Robin's test apps

All `Sokki Test*` apps (~/Applications, 0.2.3 by bundle version; "Sokki
Test Screen" 0.2.130) are built with `SOKKI_DEV_BUILD`, which turns update
checks off (`update_checks_forced_disabled`), start only in test mode, and
don't count. They are in none of the numbers. The 0.2.97 and 0.2.107 crashes
are from Robin's main app, which ran exactly those releases then (installed
1.12. 20:49 and 3.12. 03:44).

To exclude: only Robin's own Mac distorts the version list (always newest).

## Options (Robin decides)

1. **Also install when the screen locks** (recommended): when an update is
   ready and the Mac locks or goes to sleep with nothing recording, install
   then. Nobody is using Sokki at that moment, so nothing is interrupted.
   Outside Macs would catch up several times a day instead of once.
   Small change in `auto_update.rs` (the lock loop already exists).
2. Install after N minutes of no input (idle), e.g. 30 min. Catches Macs
   without a lock screen too, but may restart Sokki while someone reads.
3. Keep as is: at most one day behind; "Update now" in the footer.
4. Fewer releases (a release train, 1–2 a day): fewer versions in the
   field, also less download churn. Independent of 1–3.

Also worth doing either way: label Robin's Mac as "intern" in the private
dashboard (a local list in sokki-private, never in the repo), and show the
"not writable" case in the footer instead of only logging it.

## Decision (8.12., same day)

Robin: "Können wir nicht mehrmals am Tag einfach Sokki updaten? Wenn
einfach gerade keine dictation oder meeting recording am Start ist? Restart
geht ja eh super schnell?" Built that, instead of option 1 (install on
lock): `auto_update.rs` now checks a minute after start and then every
hour (was 4 h), and installs a downloaded update in the first minute in
which no dictation or meeting records, no meeting is processed and setup
isn't running. The first-login-of-the-day rule and its `update-day.txt` are
gone. Dropped: install on lock (still waits up to a day on a Mac that is
used all day without locking) and idle-time detection (not needed once a
plain "nothing records" is enough).

Robin then asked to avoid the restart catching someone in the window
("können wir das nicht verhindern?"). So an update also waits until
Sokki's main window has been out of front for 10 minutes (focus changes are
noted from the window event, plus each minute's check), which covers typing
in a field and reading an answer Sokki is still writing. A call that was
detected but isn't recording yet may still be cut: Robin, "ist ok". And the
loop notices a wake (wall clock jumped more than 5 minutes past the loop's
own minute) and checks the feed at once, so a Mac that slept all night
updates within minutes of waking, not up to an hour later.

Expected lag after this: a Mac that is awake gets a release within about
an hour (the next hourly check) plus the time until nothing records and
the window has been left alone for 10 minutes; a Mac that was asleep or off
gets it a minute after waking or starting, on the same conditions.

The update-check count per Mac goes up about 4× (plus one per wake); the
cockpit's Mac estimate divides by the reported average per Mac, so it
follows by itself.
