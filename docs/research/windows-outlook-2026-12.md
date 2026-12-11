# Outlook on Windows: calendar and mail (10 Dec 2026)

**Task (Robin, 10 Dec 2026):** "Meetings sollen auch rein in die Windows
app! Bau bis zur Feature parity." On the Mac, meetings get their calendar
from EventKit and send notes through Apple Mail. Windows has neither. The
question: how Sokki reads an office PC's calendar and sends from the
person's own address, and what each way needs from the person, their IT
and from us. Builds on `windows-meetings-2026-12.md`.

## Result

Two ways reach Outlook from another app. Sokki builds the one that needs
nothing from anybody now (classic Outlook's object model) and leaves
Microsoft Graph for Robin to decide, since it needs our own Microsoft
tenant and, in most companies, an IT admin.

| | Classic Outlook (COM) | Microsoft Graph |
|---|---|---|
| Works with | classic Outlook (Microsoft 365, Office 2016+), any mailbox it has, also Exchange on premises [8] | new Outlook, Outlook on the web, classic Outlook on Exchange Online, outlook.com |
| From us | nothing | a Microsoft tenant and an app registration [9][10]; publisher verification needs a registered business and a domain [13] |
| From the person | classic Outlook with a profile | sign in once |
| From IT | nothing, unless policy denies other apps sending (CIS Level 1 does [7]) | in a default work tenant, admin consent for Calendars.Read and Mail.Read [11][12] |
| Lasts | classic Outlook "supported until at least 2029" [1] | Microsoft's named replacement [3] |

### Classic Outlook (built)

- Supported "until at least 2029"; from March 2027 Microsoft recommends
  admins make the new Outlook the default, with opt-out and no automatic
  move [1][2].
- The new Outlook has no object model: no COM, VSTO or VBA [3][4]. Sokki's
  settings row says so when only the new one is installed.
- Outlook's object model guard covers recipients' addresses, an event's
  body and attendees, and `MailItem.Send`; subject, start and end are not
  guarded [5]. A program in another process gets no prompt when Windows
  Security Center reports the virus scanner as up to date (Defender
  counts) and Outlook keeps its default setting [6]. Hardened PCs
  (CIS Office benchmark, Level 1) set sending through the object model to
  "Automatically deny" [7]; Sokki then says that IT may block it.

### Microsoft Graph (not built)

- Delegated Calendars.Read, Mail.Send, Mail.Read, offline_access and
  User.Read need no admin by themselves [11], but new tenants default to
  "Let Microsoft manage your consent settings", which since late October
  2025 blocks user consent to Calendars.Read/ReadBasic and
  Mail.Read/ReadBasic for apps outside a short list of mail apps [12][14].
  In a default work tenant an ordinary user can't connect Sokki's calendar
  through Graph, verified or not.
- Mail.Send alone: risk-based step-up consent turns requests from new,
  unverified multi-tenant apps into admin requests (AADSTS90094) [15].
- Personal outlook.com accounts have no tenant policy; the consent screen
  shows "Unverified" [13].
- The app registration needs an Entra tenant (a free Azure account makes
  one) [9][16]; a desktop app uses `http://localhost` as its redirect, any
  port [10].
- Graph no longer reaches on-premises mailboxes in hybrid setups (since
  July 2023) [8]; those stay COM only.

### Other ways, ruled out

- Windows' `AppointmentStore`: packaged apps only, reading other accounts
  needs a restricted capability, and it was fed by Windows Mail and
  Calendar, which stopped syncing on 31 Dec 2024 [17][18].
- Publishing the calendar as ICS: needs an anonymous sharing policy, gives
  a public link, no attendees documented, no sending [19].

## What was built

- `crates/meeting-mail/src/outlook.rs`: late-bound `IDispatch` on
  `Outlook.Application`, each call on its own single-threaded apartment
  thread with a timeout (read 20 s, send 90 s), so a call stuck behind
  Outlook's own question never blocks Sokki; while one is stuck, the next
  answers at once.
  - Calendar: `Items.Restrict` on the default calendar with
    `IncludeRecurrences`, at most 400 events; attendees with their SMTP
    address (Exchange users through `GetExchangeUser`), response, the
    person's own addresses from Outlook's accounts; cancelled meetings
    dropped. Read only while Outlook runs (Sokki reads every few seconds
    and never starts Outlook for that): a read covers a day back and a
    week ahead and stays two minutes, or, while Outlook is closed, until
    it opens again.
  - Mail: from the account whose address the person chose (else Outlook's
    default), attachments from a temporary folder, `Send`, then waits for
    the outbox to empty. Starts Outlook when it's closed and quits it again
    unless the person opened a window meanwhile, as Apple Mail on the Mac.
  - "Stop" replies: the inbox's mails since a time, sender addresses.
- `src-tauri`: setting `outlook_calendar` (off until the person connects
  it in settings or setup); reminders, who-was-there and notes by mail
  use Outlook on Windows as they use the Mac's calendar and Apple Mail.
  Google Calendar and Gmail work as on the Mac and are preferred for mail
  when connected.
- Not built: Graph (needs Robin's decision and a tenant), meeting
  responses or creating events (the Mac doesn't either).

## How it was tested

- Unit tests (`cargo test -p meeting-mail`, runner and Mac): dates,
  Outlook's refusal read as "not allowed", every call answering at once
  without Outlook.
- On the GitHub Windows runner (no Office): `scripts/windows/fake-outlook.wsc`,
  a made-up Outlook (Windows Script Component) registered in HKCU as
  `Outlook.Application`, with a made-up calendar, account and inbox, and
  a stand-in `OUTLOOK.EXE` process. Phase M7 of
  `scripts/windows/e2e-meetings.ps1` connects it, checks the reminder for
  its Teams event, records a meeting during that event, and checks that
  the notes (HTML, transcript attached) went through its `Send` to the
  test address only and that a made-up "stop" reply in its inbox reached
  the objection list.
- Not tested: a real Outlook. The runner has no Office, and Robin decided
  (10 Dec 2026) to test Windows only on the runner. The real object model
  may differ in what the fake can't show: the guard's prompt, Exchange
  address lookup, a slow profile.

## Results

Run 48663325484 (10 Dec 2026, GitHub `windows-latest`, the made-up
Outlook), phase M7 of `e2e-meetings.ps1`:

| Check | Result |
|---|---|
| Sokki reaches Outlook through COM (`GetNamespace("MAPI")`) | yes |
| The calendar: one `Restrict` over ten days, dates in the PC's format (`dd.MM.yyyy HH:mm`) | read; the Teams event found |
| The reminder for the Outlook event (Teams) | shown |
| Who was there: the last unnamed speaker named from the event's guest list | 1 of 1 |
| Notes by mail through the person's Outlook (`Send`) | sent to the test address only; HTML body with the summary, transcript attached; 0.1 s to hand over |
| A "stop" reply in Outlook's inbox | on the objection list |

Two bugs the runs found, fixed:

- The made-up Outlook's `Restrict` couldn't read a US-format date and
  raised a type error; Sokki then reported a failed calendar read as
  "Mail could not send". The fake now parses both formats Windows writes
  (`dd.MM.yyyy HH:mm`, `M/d/yyyy h:mm AM`), and a failed read says what
  failed (`outlook.rs` `read_error`: Outlook's message, "did not answer in
  time", "refused Sokki's access").
- Not seen on a real Outlook yet: the object model guard's prompt, an
  Exchange address lookup, a slow profile (see "How it was tested").

## Sources

All read 10 Dec 2026.

1. Classic Outlook availability: https://learn.microsoft.com/en-us/microsoft-365-apps/outlook/get-started/guide-product-availability
2. Message center MC949965 (opt-out moved to March 2027): https://mc.merill.net/message/MC949965
3. New Outlook, add-ins (no COM, VSTO): https://learn.microsoft.com/en-us/office/dev/add-ins/outlook/one-outlook
4. VBA alternatives for new Outlook: https://learn.microsoft.com/en-us/microsoft-365-apps/outlook/get-started/vba-alternatives
5. Protected properties and methods: https://learn.microsoft.com/en-us/office/vba/outlook/How-to/Security/protected-properties-and-methods
6. Security behavior of the Outlook object model: https://learn.microsoft.com/en-us/office/vba/outlook/how-to/security/security-behavior-of-the-outlook-object-model
7. CIS Microsoft Office Enterprise L1, object model prompt when sending: https://www.tenable.com/audits/items/CIS_Microsoft_Office_Enterprise_v1.2.0_L1.audit:26e535ed4264e82700f8ebc68302ba70
8. Graph and hybrid mailboxes: https://learn.microsoft.com/en-us/graph/hybrid-rest-support
9. Register an app: https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app
10. Redirect URIs: https://learn.microsoft.com/en-us/entra/identity-platform/reply-url
11. Graph permissions reference: https://learn.microsoft.com/en-us/graph/permissions-reference
12. App consent policies: https://learn.microsoft.com/en-us/entra/identity/enterprise-apps/manage-app-consent-policies
13. Publisher verification: https://learn.microsoft.com/en-us/entra/identity-platform/publisher-verification-overview; Partner Center verification: https://learn.microsoft.com/en-us/partner-center/enroll/understand-the-verification-process
14. MC1163922 (mail and calendar added): https://learn.microsoft.com/en-us/answers/questions/5572742/clarification-on-mc1163922
15. Risk-based step-up consent: https://learn.microsoft.com/en-us/entra/identity/enterprise-apps/configure-risk-based-step-up-consent
16. Create a tenant: https://learn.microsoft.com/en-us/entra/fundamentals/create-new-tenant
17. App capability declarations: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations
18. End of Windows Mail and Calendar: https://support.microsoft.com/office/outlook-for-windows-the-future-of-mail-calendar-and-people-on-windows-11-715fc27c-e0f4-4652-9174-47faa751b199
19. Publishing calendars: https://learn.microsoft.com/en-us/exchange/sharing/publish-subscribe-calendars
