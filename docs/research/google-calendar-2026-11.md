# Google Calendar as a direct calendar source (Nov 2026)

**Date:** 2026-11-30. **Task:** Robin (via the release manager): "Ich will eig gar nicht, dass das über apple kalender läuft – den nutze ich eigentlich nie. Geht das nicht direkt über Google?" Google Calendar becomes a calendar source of its own for the meeting reminder, the event match of a recording (guests, agenda); EventKit stays as a second source. First work out scope, verification, Workspace admins, auth and polling, then design (four versions) and build.

## First: why the reminder missed on 2026-11-30

Not Robin's setup. The event was in macOS Calendar (three Google CalDAV calendars hold it, with the Meet link in the notes and five guests). Sokki's own bug: `swift/calendar.swift` made a new `EKEventStore` on every call, on Rust threads without an autorelease pool. The startup pass over 43 older meetings plus the reminder's 5 s tick ran into EventKit's per-process connection limit two seconds after launch; from then on every fetch returned nothing. Only the system log said so:

- "Client tried to open too many connections to calaccessd. Refusing to open another"
- `EKCADErrorDomain` 1021, "All retries exhausted for CADDatabaseFetchCalendarItemsWithPredicate"

That was every 5 s from 2026-11-29 14:08:29 until the next restart. Fix: one shared store inside an `autoreleasepool`, an `{"error": …}` answer when the store sees no calendars, a warning in sokki.log, and log lines for the watcher's state (`meeting/reminder.rs`). Apple's guidance is one long-lived store per app (EKEventStore documentation).

So Robin's Google calendars reach Sokki through macOS already (his Google accounts are added to the Mac). The direct Google source is for people who don't use the Mac's accounts, and for Robin, who doesn't want to depend on them.

## Scope

| Scope | Gives | Class |
|---|---|---|
| `calendar.events.readonly` | events on all calendars the person can see | sensitive |
| `calendar.readonly` | the same plus calendar list, settings, free/busy | sensitive |
| `calendar.calendarlist.readonly` | the list of calendars only | sensitive (narrow) |

Sokki needs events (title, start, end, attendees with their answers, organizer, location, description, conference link). The Calendar API puts the Meet link in `hangoutLink` / `conferenceData`, so no parsing of the description is needed for Meet. **Pick `calendar.events.readonly`**, reading the `primary` calendar. Google asks for the narrowest scope and turns down broader ones in review. Choosing more calendars (design D) also needs `calendar.calendarlist.readonly`; add it only if Robin picks D.

## Verification (Google's review)

- Sensitive scopes need Google's review before accounts outside the test list can grant them. Restricted scopes (Gmail read) also need a paid security assessment (CASA); sensitive ones don't.
- What the review asks for: a verified domain (sokki.org), homepage and privacy policy on it, a justification per scope with why a narrower one isn't enough, and a demo video showing the consent screen and the feature. Google says about 3–5 business days for sensitive scopes.
- Sokki's Google project (sokki-515722) is already in **Testing** for `gmail.send` (`gmail_account.rs`, `GOOGLE_VERIFIED = false`), with Robin as test user. The calendar scope joins the same review: one submission covers both.
- **Before the review:** up to 100 test users. They see "Google hasn't verified this app" and can go on. In Testing, a refresh token expires after **7 days**, so a test user signs in again weekly (Sokki's project is "In Produktion", unverified: no 7-day limit, see Live test). Sokki must show that plainly ("Google-Zugang abgelaufen, neu verbinden"), not fail silently.
- **Shipping to others before the review:** no. Without it, everyone but the test users gets "Access blocked". The option stays hidden behind the same switch as Gmail (`meetings.gmail_testing`) until `GOOGLE_VERIFIED` is true.

## Google Workspace accounts (Robin's work account)

- A Workspace admin decides which third-party apps may use the company's Google data (Admin console › Security › API controls). Apps the admin hasn't configured count as "unconfigured", and the admin can block them, or block all sensitive scopes for untrusted apps.
- What the person sees then: Google's error page ("Access blocked: <company> has not approved this app" or similar), and in current Workspace often a button to **ask the admin**; the request lands in the admin's list in the console (Google, "Review & manage third-party app access requests").
- Sokki gets `access_denied` / `admin_policy_enforced` back on the loopback. It shows "Deine Firma lässt Sokki noch nicht zu" with the way out: another account, or the Mac calendar (designs: fourth state).
- For Robin: whether his company allows unconfigured apps is unknown until he signs in once. If it is blocked, his admin has to trust Sokki's client ID; then nothing more is needed on his side.

## One Google connection or two

The Gmail connection (`gmail.send`) belongs to whichever account sends the notes. Robin's connected sender is a private address, but his meetings are in his **work** calendar. So the calendar can't simply add a scope to the Gmail connection: it is a **connection of its own, per account**, with its own refresh token (Keychain service `org.sokki.gcal`, one entry per account). When the calendar account is the Gmail account, incremental auth (`include_granted_scopes=true`) still lets Google show only the new scope.

## Polling and quota

- `events.list` on `primary` with `singleEvents=true`, `orderBy=startTime`, `timeMin = now − 6 h`, `timeMax = end of tomorrow`. That is one request per poll and account.
- Every 5 min, plus right away on wake and when the reminder window opens. Before a due event, the reminder works from the last answer: an event fetched 5 min ago still fires at T−60 s. Robin's per-user limit is 600 requests/min, and the project's is 10,000/min. One request per 5 min per person is nothing.
- A `syncToken` (incremental sync) saves little at this size. A full window each time is simpler and survives token expiry (410 Gone). It isn't used.
- Offline: the last good list stays in memory, and the reminder runs on it. Errors are logged once per change, like EventKit's now.
- Push notifications (`events.watch`) need a public HTTPS endpoint, so a server of ours. They are not used.

## Privacy

- The browser goes to Google, Google redirects to `127.0.0.1` on the Mac (loopback + PKCE, as for Gmail), and the token goes into the macOS Keychain.
- Event data comes straight from `www.googleapis.com` to the Mac, stays in memory, and the meeting's matched event is kept in its folder (`event.json`), as with EventKit. Nothing goes to a server of ours.
- Disconnecting revokes the token at Google (`oauth2.googleapis.com/revoke`) and deletes it from the Keychain.

## Robin-only steps

1. Google Cloud console, project sokki-515722: enable the **Google Calendar API**, and add `calendar.events.readonly` to the consent screen's data access. An agent can do this in the preview browser only if it has Robin's Google login there; otherwise Robin does it (two clicks each).
2. Sign in once in Sokki with his work account ("Verbinden …"), and answer Google's screens. If his company blocks the app, press "request access".
3. Later, for everyone: the review submission (demo video, justification). An agent drafts it; Robin submits, because it runs under his Google account.

## Live test (2026-11-30, evening)

Task (Robin): "Bitte teste alles für mich … wo auch immer möglich im Hintergrund." Done with `crates/meeting-mail/examples/gcal_live.rs`, the app's own sign-in (`gmail::sign_in_for` + `gcal::SCOPES`) and read (`gcal::fetch`) without its window, the consent clicked in Chrome.

- **Robin's Workspace account is not blocked.** Google shows "Google hat diese App nicht überprüft" → "Erweitert" → "Sokki öffnen (unsicher)", then the consent.
- **Google's consent shows the calendar as an unticked checkbox** ("Termine in allen Kalendern abrufen"). Whoever just clicks "Weiter" grants no calendar; Sokki then says so (`no_calendar_scope`, "Neu verbinden und den Kalender anhaken").
- Result: sign-in OK, calendar scope granted, today and tomorrow read: 4 events, 3 with a call link, 3 with guests. Only counts were printed.
- **Project state (Cloud Console, sokki-515722, Robin's second Google account):** the Calendar API was already on. The app is "In Produktion", external, not verified, and 1 of the 100 users counts toward the cap. In production, refresh tokens don't expire after 7 days; that limit only applies to apps in "Testing". The data-access review for `gmail.send` is in progress.
- **Not done:** adding `calendar.events.readonly` on the Data access page. Saving it "updates your verification request", which would put the running Gmail review into a new state. Robin decides when. Requesting the scope works without it, with the unverified warning.
- **Not tested here:** the "Verbinden" button in the installed app. Its window was closed, and opening it would bring it to the front. The app's path after the sign-in (Keychain, a read every 5 min, reminder) is covered headless (`scripts/test-meeting-reminder.sh google`).

## Designs (2026-11-30)

Four versions each on the canvas, Robin picked:

- **Settings: "Kalender A"**, its own group "Kalender" under Settings › Meetings, a row per Google account and one for the Mac. Dropped: B (inside the reminder's group: mixes the source with the reminder switch), C (pick one source: Robin may want both), D (accounts and single calendars: needs the broader `calendar.calendarlist.readonly` scope).
- **Setup: "Einrichtung 4"**, its own step after Permissions that shows the reminder first, then asks (Robin: "dann weiß man was einen erwartet"). Dropped: 1 (a row in Permissions: the screen already holds five rows), 2 (one Google row for Gmail and calendar: breaks when the calendar is a work account and Gmail private), 3 (own step with two source cards: says less about what you get).
- A Workspace block can't be told apart from a cancelled sign-in (Google's page never redirects back), so after any failed Google sign-in setup makes the Mac calendar the main button.

Screenshots: `docs/assets/meeting-reminder/setup-calendar-*.png`.

## Sources

- Sensitive scope verification: https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification
- Verification requirements: https://support.google.com/cloud/answer/13464321
- App audience, test users, Testing vs. production: https://support.google.com/cloud/answer/15549945
- 7-day refresh tokens in Testing (Google staff, forum): https://groups.google.com/g/adwords-api/c/Z_kihrf6VCE
- Workspace admins, unconfigured apps: https://support.google.com/a/answer/60757 and access requests: https://support.google.com/a/answer/16484119
- Calendar API quota: https://developers.google.com/calendar/api/guides/quota and usage limits https://developers.google.com/calendar/pricing
- Incremental sync: https://developers.google.com/calendar/api/guides/sync
- Sokki: `crates/meeting-mail/src/gmail.rs` (OAuth), `src-tauri/src/meeting/gmail_account.rs` (Keychain, `GOOGLE_VERIFIED`), `src-tauri/swift/calendar.swift` (EventKit).
