# Research: what makes a top supporter tier convincing

**Date:** 7 Dec 2026.

**Task.** Robin (7 Dec 2026): "ich glaube das Patron Angebot muss noch besser
werden. Gerade ist das gar nicht überzeugend. Vielleicht sowas wie: Highest
weight for bug reports & feature requests, oder so?" The €59 Patron tier gave
only "your name in Sokki's credits" on top of Community. One research agent
checked what the top tiers of comparable solo and open-source projects give,
how "priority" perks are phrased, and what actually sells a top tier. It builds on
`supporter-tiers-2026-11.md` (paid voting ruled out) and
`supporter-pricing-2026-12.md` (€15 / €29 / €59).

## Result

### Top tiers that exist (vendor pages, 7 Dec 2026)

| Project | Top tier | What an individual gets |
|---|---|---|
| Obsidian Catalyst | VIP $100 once | early access, insider channels, badge; no support priority, no say on features |
| Spokenly | Local+ $39 once | features + "Priority support" (no response time); the only individual-priced priority perk found |
| Superwhisper | Pro (lifetime $249.99 per third-party listings) | "Priority support" on the plans page |
| VoiceInk | $25–49 once | nothing extra; "email me directly" is for everyone |
| Anthony Fu | $32/mo | "Bug reports and feature requests are prioritized." |
| Dean Attali | $500/mo | "Monthly one-on-one 30 minute chat"; issues "prioritized, within reason" |
| sdotwinter | $100/mo | "Priority bug triage for your reports · Up to 2 priority issues per month · Response target: within 5 business days" |
| Caleb Porzio | $29/mo | sponsor-only screencasts and code, no access perks |
| sindresorhus, Evan You, curl, Neovim | $1,000–4,000/mo | logos, names, thanks; no priority |
| Krita Dev Fund | Diamond €250 | badge, name in the credits |
| Ghostty | donation | none; the maintainer stays "final authority on all decisions" |

Not verified: Blender Dev Fund (site 403), MacWhisper (page didn't load),
Kagi "Visionary" (gone from the pricing page).

### How priority is phrased when it is offered

- As a **target with a cap**, not a guarantee: "response target", "within
  reason", "up to 2 per month", "no custom development included".
- It promises **attention** (triage, an answer), never a fix by a date.
- GitHub has no sponsor badge on issues (requested in community discussion
  8778); a label action (`is-sponsor-label-action`) is the workaround.
- Polar's issue badges marked money pledged per issue, i.e. paid voting,
  which `supporter-tiers-2026-11.md` already ruled out.

### What sells a top tier

- Porzio, ~$1M total: ~$725k from sponsor-only content, ~$200k from company
  logos, ~$5k from "buy me a coffee" sponsors. Thanks and badges barely sell;
  something only sponsors get does.
- His advice: name a tier after the person it suits, not the amount.
- GitHub (2022): company sponsorships average ~15× an individual's; the
  expensive tiers are bought by companies.
- Survey of sponsors (arXiv 2202.05751): people pay out of appreciation or
  dependence; few maintainers offer perks, and those who do offer short
  30–60 min calls at high tiers.
- No published data found on what share picks the top tier, or on access
  perks vs credits. The decoy effect's famous 16/0/84 split comes from one
  small classroom test.

### Warnings

- Jeff Geerling: "donations are not a contract"; sponsors are "not 'buying'
  my time or attention".
- FOSSHub's sponsorship guide (now 410, via search snippet): calls, priority
  queues and guaranteed response times "consume the time the sponsorship was
  meant to protect".
- Sonar: 58% of maintainers have quit or considered quitting a project.
- Calls appear only at about $500/month or more in the tiers found.

## What this means for Sokki's Patron (€59, once)

A promise a solo maker can keep for years: Patrons' bug reports and wishes
are **read and answered first**, within a stated target, in a place Robin
already watches (Sokki's Slack). No promise of a fix, no change to the
roadmap vote (one supporter, one vote). Four versions went to Robin (7 Dec
2026): A direct line (Patrons' Slack channel, answer within 3 working days,
one wish a year built or a reason given), B one 30-min call, C designs shown
to Patrons first, D "weighs the most" with no time or place. Recommended: A.

## Decision (7 Dec 2026)

Robin picked A, then: "viel zu viel Text, design da um bitte". Four shorter
cards (A1–A4) followed; he took A1 with changes: "Answers within 2 working
days, rather. And rather than one wish a year: Highest weight on feature
requests & bugs." Community lost the roadmap vote, early builds ("empty words") and "soon: private skills"
("the skill library is scrapped for now") and got "Higher weight on your
bugs & feature requests" instead. Robin then dropped early builds ("empty
words") and the Patron's own Slack channel ("nevermind that"): Patrons get
answers within 2 business days in Sokki's Slack. Dropped: B (call; time per Patron),
C (designs first; work per design), D (no time or place, as vague as
before), A2–A4 (a headline line or fine print; A1 reads like the other two
cards). "Weight" is attention, not paid voting: no build promise, and the
terms say so.

## Sources

https://obsidian.md/help/catalyst ·
https://spokenly.app/pricing ·
https://superwhisper.com/docs/billing/plans.md ·
https://tryvoiceink.com/ ·
https://www.raycast.com/pricing ·
https://github.com/sponsors/antfu ·
https://github.com/sponsors/daattali ·
https://github.com/sponsors/sdotwinter ·
https://github.com/sponsors/calebporzio ·
https://github.com/sponsors/sindresorhus ·
https://github.com/sponsors/yyx990803 ·
https://github.com/sponsors/tannerlinsley ·
https://github.com/sponsors/bagder ·
https://github.com/sponsors/neovim ·
https://fund.krita.org/ ·
https://opencollective.com/excalidraw ·
https://ghostty.org/docs/sponsor ·
https://gist.github.com/Danack/f99f417a43fc8258babc26704b28f72f ·
https://github.com/orgs/community/discussions/8778 ·
https://github.com/JasonEtco/is-sponsor-label-action ·
https://docs.polar.sh/maintainers/issue-funding ·
https://calebporzio.com/i-just-cracked-1-million-on-github-sponsors-heres-my-playbook ·
https://calebporzio.com/i-just-hit-dollar-100000yr-on-github-sponsors-heres-how-i-did-it ·
https://github.blog/open-source/maintainers/4-trends-shaping-open-source-funding-and-what-they-mean-for-maintainers/ ·
https://arxiv.org/html/2202.05751v1 ·
https://en.wikipedia.org/wiki/Decoy_effect ·
https://www.jeffgeerling.com/blog/2020/saying-no-burnout-open-source-maintainer/ ·
https://www.jeffgeerling.com/blog/2022/burden-open-source-maintainer/ ·
https://www.fosshub.com/resources/sustainability/sponsorships/ ·
https://www.sonarsource.com/blog/maintainer-burnout-is-real/
