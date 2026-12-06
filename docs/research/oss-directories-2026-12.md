# Open-source alternative directories: rating, listing, traffic (5 Dec 2026)

**Task (Robin, 5 Dec 2026):** find pages that list open-source replacements
for paid tools, rated by people; then: how does a tool get listed there, and
do people actually use them to find tools? Relevant for the Sokki launch
(planned Tue 8 Dec, see `launch-date-outreach-2026-11.md`).

## Which directories carry a human rating signal

| Site | Signal | Open-source filter | Listing |
|---|---|---|---|
| alternativeto.net | user likes + comments per app | URL `?license=opensource` works | free account → "Suggest new application"; backlog of "several thousand apps", no promised date; paid priority review 1–2 business days (fee shown at checkout, not on the FAQ; "does not buy approval"); developers can get edit access to their own page |
| saashub.com | mostly "social mentions" count, very few reviews | separate `/open-source/<x>-alternatives` page; unreliable (tags Discord and Telegram as open source) | free; "SaaSHub Submit" pushes a verified product to 110 other directories |
| openalternative.co | none shown (no likes, votes, reviews) | everything is open source | form (name, URLs, proprietary alternative it replaces); reviewed for open-source licence + active maintenance; details on `/submit` need sign-in |
| OPEN_SRC.ME | claims community upvotes | – | domain did not resolve on 5 Dec 2026 |

AlternativeTo FAQ rules that matter for us: no links/emails in descriptions;
no advertising via user profiles or lists; incentivised upvotes or sock
accounts can make "the algorithm drop" a product's rank; it declines "a thin
wrapper around someone else's model" (Sokki runs its own local models, so it
is not that, but the description should say so).

## Is anyone using them

- AlternativeTo: about 3.75 M visits in Jan 2026, average session 6 min
  (Semrush estimate; Similarweb figures need an account). Pages rank in Google
  for "<tool> alternative", which is where most of the traffic comes from.
- OpenAlternative: testimonials on its own pages claim a 10–20 % traffic bump
  from a homepage feature. Self-reported, treat as promotional.
- SaaSHub tracks ~425 inbound links to AlternativeTo vs 5 mentions of
  OpenAlternative: AlternativeTo is the one people link to.

## The category Sokki would land in

`alternativeto.net/software/otter-ai/?license=opensource` on 5 Dec 2026:
12 of 50 open-source Otter.ai alternatives, top likes Diktafon 24,
oTranscribe 18, anarlog 17, Yogurt 12, Amurex 12, VoiceInk 9, Meetily 4.
The open-source meeting-notes category is thin: a few dozen likes put an
app near the top. The page is not sorted strictly by likes.

## Sokki's status against the requirements

Public repo, MIT + GPL-3.0 (the shipped Mac app is GPL-3.0), notarized
releases, homepage sokki.org: meets OpenAlternative's open-source and
maintenance check. No Sokki page found on 5 Dec 2026: SaaSHub `/sokki`
returns 404, OpenAlternative `/sokki` serves its generic page, and a site
search on alternativeto.net finds nothing (direct fetches get 403). Natural parents on AlternativeTo: Otter.ai, Granola,
Wispr Flow, Superwhisper (via "Suggest Alternatives" on each page).

## Submissions (6 Dec 2026)

Robin: "do it, yes … don't pay money for anything".

- **AlternativeTo: submitted, free queue.** Account `sokki`, signed in with
  the feynnon GitHub account. Licence GPL-3.0, pricing Free, platforms Mac +
  Homebrew, released 2026-11-18, icon and two screenshots from the public
  repo. Alternatives linked: Handy STT, Otter.ai, Granola, Wispr Flow,
  Superwhisper. Page: https://alternativeto.net/software/sokki/ (pending
  review). After submitting, the site offers paid review: priority $15,
  "human content review" $29, both declined.
- **OpenAlternative: not submitted.** Its guidelines require 50+ stars, or
  250+ if the repo is under 6 months old (Sokki: 4 stars), a commit within
  3 months, and no "rebranded forks". Submit once the repo passes 250 stars;
  name the Handy origin and what Sokki adds. Free listings go live one per
  weekday ("a few months" wait); paid packages skip the queue.
- **SaaSHub: left to Robin.** Its submit page says AI agents should ask
  their human to submit, and continuing accepts its terms. Form:
  saashub.com/services/submit, website URL first, then categories and
  competitors (missing competitors push a product to the back of the queue);
  verifying with an email on the product's domain raises priority.
- **Name clash:** GitHub has two other macOS dictation repos called "sokki"
  (yansfil/sokki, Okabe-Junya/sokki). Neither is on AlternativeTo.

## Sources

- https://alternativeto.net/faq
- https://alternativeto.net/software/slack/?license=opensource
- https://alternativeto.net/software/otter-ai/?license=opensource
- https://www.saashub.com/submit
- https://www.saashub.com/open-source/slack-alternatives
- https://www.saashub.com/compare-alternativeto-vs-openalternative
- https://openalternative.co/alternatives/slack
- https://ideaproof.io/launch-directories/open-alternative
- https://pl.semrush.com/website/alternativeto.net/overview
