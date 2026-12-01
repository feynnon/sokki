# Which calendar events are the user's own (2026-12-01)

**Task.** Robin got two meeting reminders at 14:00 for meetings that were
not his: they were colleagues' meetings. Find out where they came from, and
make Sokki remind only of the user's own meetings, for every user.

## Diagnosis (Robin's Mac, numbers only)

- The Mac's calendar holds the work Google account via CalDAV. In it:
  the user's own calendar, the user's private Google calendar (shared into
  the work account), and **5 colleagues' calendars** the user had added in
  Google Calendar ("Meine Kalender" on calendar.google.com/calendar/syncselect,
  all ticked). Apple's database marks these with `sharing_status = 2` and
  the colleague's address in `shared_owner_address`; the user's own calendar
  has owner = self.
- Both 14:00 events sat in two of those colleague calendars. The user was
  **not** among their 3 participants.
- EventKit's `EKParticipant.isCurrentUser` marked the **colleague** (the
  calendar's owner) as "me". Apple's docs say it is "the owner of this
  account" — in practice it is the calendar's owner. So Sokki's existing
  checks (declined by me, others present) passed.
- Same cause, second effect: of the last 27 recordings with a calendar
  event, 6 were matched to an event in a colleague's calendar
  (`event.json` without the user among the attendees), which also feeds
  the guests for "notes to everyone".
- Sokki's direct Google Calendar read is not affected: it reads only each
  account's primary calendar.

## How others decide (sources)

| App | Rule |
|---|---|
| Fathom | Primary calendar only; events elsewhere count as "Impromptu" [1]; auto-record by internal/external/impromptu [2] |
| Granola | Primary calendar by default; other calendars can be switched on in Settings › Calendar [3] |
| Otter | Auto-join "meetings with a video link" or "meetings where I am the host" [4] |
| Fireflies | One calendar; all, "only meetings that I own", or with teammates [5][6] |
| tl;dv | All / selected meetings, filters by internal/external, attendance, title, domain [7] |
| Read.ai | All by default; can limit to "events I'm hosting" [8] |
| Notion Calendar | Per calendar: hide, or leave out of the menu bar and its notifications [9] |

Google: syncselect decides which calendars reach Apple devices; by default
the user's calendars, others only when ticked [10].

The common rule: **the user's own (primary) calendar by default, more by
choice.** None filters on accepted RSVPs.

## What Sokki does now

- Smallest rule that the real case needs: a calendar counts unless it names
  an owner who isn't the user. The user's addresses are every account's own
  address (from EventKit) plus the connected Google accounts and the Gmail
  sender, so the user's private calendar shared into the work account still
  counts. Calendars without an owner (local, iCloud, subscribed) count.
- `meetings.own_calendars` (names) replaces the rule when set: then exactly
  those calendars count. No UI yet: no real case needs it; settable with
  `sokki config`.
- Applies to everything that reads the Mac's calendar: reminders, the
  meeting's event and guests (mail, Slack).
- Not chosen, and why:
  - Attendee rule ("only events where I'm organizer or accepted"): fails
    here, EventKit marks the colleague as "me".
  - Only the primary calendar, as Fathom: would drop the user's private
    calendar shared into the work account (Robin's real setup).
  - A calendar picker in Settings: extra UI without a real case; the
    setting covers the rare one.

## Sources

1. https://help.fathom.video/en/articles/5291969
2. https://help.fathom.video/en/articles/294208
3. https://docs.granola.ai/help-center/getting-started/syncing-your-calendars
4. https://help.otter.ai/hc/en-us/articles/26010355877911-Choose-which-meetings-Otter-Notetaker-records
5. https://guide.fireflies.ai/articles/4246295295-what-calendars-are-supported
6. https://guide.fireflies.ai/articles/5074225515
7. https://intercom.help/tldv/en/articles/14441473-auto-record
8. https://support.read.ai/hc/en-us/articles/15107064280851-I-don-t-want-Read-to-join-all-my-meetings-what-are-my-options
9. https://www.notion.com/help/notion-calendar-settings
10. https://support.google.com/calendar/answer/99358
11. https://developer.apple.com/documentation/eventkit/ekparticipant/iscurrentuser
