# Research: supporter tiers, community, paid voting, contributor trust

**Date:** 29 Nov 2026.

**Task.** Three research agents, run in parallel, checked Robin's tier idea from 29 Nov:
- €10: a supporters' community (Slack?) as a filter for "serious people", with visible contribution amounts.
- €20: switch off the Sokki line (10 and 20 might be swapped).
- Feature requests count only from supporters, and pledges vote them up.
- €100: apply to contribute code, to keep out people who plant security holes.

The agents' questions:
1. Community platforms, automatic access from Polar, Ko-fi or GitHub Sponsors, and leaderboard privacy.
2. Paid voting and bounty precedents, real tier ladders, and pricing.
3. Contributor trust (xz-utils) and the German law and tax frame.

This document builds on `supporter-licence-2026-11.md`.

## Result

### 1. Where the community lives
- **Slack is ruled out.**
  - The free plan hides history older than 90 days and deletes it after one year [1][2].
  - Invite links last 30 days, for at most 400 people [3].
  - The invite API exists only on Enterprise Grid [4].
  - The nonprofit plan needs charity status [5].
- **Polar grants access automatically.**
  - *Discord benefit:* Polar adds the buyer to the server with a role [6].
  - *GitHub benefit:* Polar invites the buyer to a private repo in a free organization [7].
  - *Revocation:* a one-time purchase keeps its benefits for good, and Polar takes them away only on a refund [8].
- **Ko-fi** grants Discord roles automatically only for memberships, not for one-time payments [9].
- **GitHub Sponsors** grants private-repo access for a tier, apparently for monthly tiers only (2022 thread, not re-verified) [10][11].
- **GitHub Discussions** has no sponsors-only category. GitHub's own advice is to use the Discussions of a sponsors-only repo instead [11].
- **Zulip Cloud Standard** is free for open source and keeps full history [12]. **Matrix** is free too. Both need our own invite bot.
- **Showing who gave how much:**
  - I found no documented backlash.
  - Obsidian shows tier badges that buyers claim themselves, so showing one is opt-in [13].
  - Open Collective lets a donor hide their name, but the amount stays public [14].
  - Recommendation: show badges or tiers, never amounts, and off by default.
- **Best fit:** a private repo in a free GitHub organization, with Polar's GitHub benefit and the repo's Discussions as the space.
  - It is free and fully automatic.
  - Its history lasts and can be searched.
  - Developers already have accounts there.
- **Add Discord** through Polar only if people ask for live chat.

### 2. Paid feature voting
- **Bountysource**
  - In 2020 it tried to keep unclaimed bounties. It stopped paying out in 2023 and its owner went bankrupt [15][16].
  - About $21.7k of finished work was left unpaid, by one developer's own count [17].
- **Gitcoin** handed its bounties to another platform in 2023 and closed its software unit in 2025 [18][19].
- **Polar** put its own issue funding into maintenance mode in July 2024, then sunset it and stopped taking new pledges [20][21].
  - Its FAQ called pledges paid after completion "less of a guarantee" [22].
  - It added VAT handling to them [23].
  - In short, Polar dropped the exact mechanism Robin is considering.
- **Do bounties work?** A study of 3,509 Bountysource issues found that bounties on long-standing issues risk "wasting money" [24].
- **Blender:** donors get "no decision-making power" over the roadmap [25].
- **Godot:** sponsors "cannot request features" outside its priorities [26].
- **Canny and Featurebase** rank requests by customer revenue, but that is a B2B SaaS practice [27].
- **Against "requests count only when you pay":** Jeff Kaufman argues that people would simply stay quiet [28].
- **Closest precedent:** elementary OS. A $50/month sponsor buys at least an hour of investigation, not a promise to build [29].
- **Conclusion:** one supporter gets one vote, whatever they gave. Money never sets the order.

### 3. Tier ladders that exist
- **Obsidian Catalyst:** $25 / $50 / $100 once. Every tier gets early access; higher tiers add a lounge and a badge. No app features [13].
- **Caleb Porzio:** sponsor-only screencasts took him from about $40k to over $100k a year [30].
  - His tiers: $9, then $14, plus a $7 tier with no perks for people who just want to say thanks.
  - He warns: "The biggest mistake … is offering too small of a first tier" [30].
- **VoiceInk:** $25 / $39 / $49 once [31].
- **Material for MkDocs Insiders:** sponsorware. It ended in Nov 2025 and made everything free [32].
- **mkdocstrings:** its maintainer said the model "doesn't scale well" [33].
- **Overcast:** about 20% paid under freemium. Patronage needed only 5% to break even, but that was a projection [34][35].
- **Removing branding** is a common paid perk in SaaS (Tally needs Pro to drop its "Made with Tally" line) [36]. Users complain when removal needs an expensive tier [37].

### 4. "Pay €100 to apply to contribute code"
- **xz-utils (2024):** "Jia Tan" spent about two years earning trust with small, useful patches, while what look like fake accounts pressured the maintainer [38]. The backdoor was only in the release tarballs [38][39].
  - OpenSSF says the defence is supporting maintainers; automated checks rarely catch this kind of attack [40].
  - €100 costs such an attacker nothing. A "paid and approved" status would even add to the trust that was abused [inference].
- **No project charges for the right to contribute.**
  - The nearest models: sponsors-only Insiders repos, which sell early access rather than merge rights and still drew "antithetical to open source" criticism [11][41].
  - Contributor licence agreements (CLAs) already cost drive-by patches [42][43].
  - The Steinmacher et al. review of 291 studies lists the barriers that keep newcomers out [44]. A fee would be one more.
- **What protects Sokki instead:**
  - Maintainer-only merges with required review.
  - Branch rulesets.
  - A Kubernetes-style trust ladder: contributor, then member after about 5 PRs with two sponsors, then reviewer [45][46].
  - GitHub's approval step before a first-time contributor's workflows run [47].
  - Actions pinned to commit SHAs (tj-actions leak, CVE-2025-30066) [48].
  - No `pull_request_target` workflows that run fork code. Public repos block that trigger by default from 2 Dec 2026 [49].
  - Signing and notarisation keys kept out of any workflow a PR can reach.
- **Sokki today (checked 29 Nov 2026):**
  - No workflow uses `pull_request_target`.
  - 8 action references in 2 workflows use version tags (`@v4`) rather than commit SHAs. This is now in KNOWN_ISSUES.md.
  - The most valuable targets are the releases, built locally by `scripts/release.sh`, and their notarisation.

### 5. Germany (frame, not advice; confirm with a Steuerberater)
- **Kleinunternehmer (§19 UStG, since 2025):**
  - The limits are €25,000 last year and €100,000 this year.
  - The €100k limit is a hard cut: the sale that crosses it is already taxed normally [50][51].
- **Polar** buys the licence from the developer and resells it [52].
  - The developer's sale to Polar (US) is taxed where the buyer sits, so not in Germany, and probably does not count towards the threshold [inference; 53].
  - Reverse charge only applies when the developer buys foreign services himself [54].
- **Donations:**
  - Only a tax-privileged body can issue a Spendenquittung [55].
  - Finanzamt NRW treats donations given *because of* someone's activity as taxable income [56].
  - Software development is freelance work or a business depending on the case [57].
- **Selling a perk** (community, switching off the line) is a sale. It has to go through Polar, which handles the VAT.
- **Ko-fi** is not a merchant of record. A perk sold there would make the developer the seller [inference]. So Ko-fi stays a plain "thank you" with nothing in return.
- **Withdrawal:** EU consumers have a 14-day right of withdrawal for digital content. It ends early only with express consent, an acknowledgement, and a confirmation on a durable medium [58][59].
  - Polar's buyer terms keep consumer rights [60].
  - How Polar's checkout collects that consent is not verified.

## Recommendation (Robin decides; nothing built)

The designs are on the Sokki app canvas, page "Offen", row "Stufen" (1–4). I recommend **Stufen 2**:
- **€10, Supporter:** switch off the Sokki line, and a badge if you want one. This matches the memory "≥ €10".
- **€25, Community:** everything in Supporter, plus:
  - the supporters' space (a private GitHub repo, invites by Polar)
  - one vote on the roadmap
  - early builds
- **€49, Patron:** everything in Community, plus your name in the credits, and Sokki never asks you for support again (Robin, 30 Nov 2026; was €99, then €39).
- **No paid voting:** one supporter, one vote.
- **Code contributions:** open to everyone, without a fee. Protection comes from review, the trust ladder and pinned Actions.

Robin's own ladder is drawn as Stufen 1 for comparison.

**Open decisions for Robin:**
1. Which ladder: 1, 2, 3 or 4.
2. Which price switches off the Sokki line: €10 or €20. The code says €20, the memory says €10.
3. Where the space lives: GitHub (recommended) or Discord.
4. Whether supporter badges are shown publicly. Only with the supporter's consent, and never with amounts.

## Sources

1. https://slack.com/help/articles/115002422943
2. https://slack.com/help/articles/27204752526611
3. https://slack.com/help/articles/201330256
4. https://api.slack.com/methods/admin.users.invite
5. https://slack.com/help/articles/204368833
6. https://polar.sh/docs/features/benefits/discord-access
7. https://polar.sh/docs/features/benefits/github-access
8. https://polar.sh/docs/concepts/benefits
9. https://help.ko-fi.com/hc/en-us/articles/360020363857
10. https://github.com/orgs/community/discussions/14379
11. https://github.blog/2022-02-02-new-sponsors-only-repositories-custom-amounts-and-more/
12. https://zulip.com/for/open-source/
13. https://obsidian.md/help/catalyst
14. https://documentation.opencollective.com/giving-to-collectives/contributing
15. https://blog.elementary.io/goodbye-bountysource-hello-github-sponsors/
16. https://en.wikipedia.org/wiki/Bountysource
17. https://community.mautic.org/assemblies/product-team/f/39/debates/2
18. https://support.gitcoin.co/gitcoin-knowledge-base/misc/cgrants-bounties-and-hackathons-sunsetting-faq/whats-happening-to-the-hackathons-and-the-bounties-program
19. https://www.theblock.co/post/352055/ethereum-public-goods-funding-protocol-gitcoin-winding-down-its-software-division
20. https://github.com/collective/icalendar/discussions/697
21. https://polar.sh/openstatusHQ/openstatus/issues/33
22. https://docs.polar.sh/support/faq
23. https://www.github.com/polarsource/polar/discussions/3001
24. https://arxiv.org/pdf/1904.02724
25. https://fund.blender.org/funding-policy/
26. https://fund.godotengine.org/corporate-sponsorship
27. https://canny.io/blog/?p=3133
28. https://jefftk.com/p/yes-to-feature-requests-no-to-entitlement
29. https://blog.elementary.io/goodbye-bountysource-hello-github-sponsors/
30. https://calebporzio.com/i-just-hit-dollar-100000yr-on-github-sponsors-heres-how-i-did-it
31. https://tryvoiceink.com/
32. https://squidfunk.github.io/mkdocs-material/blog/2025/11/11/insiders-now-free-for-everyone/
33. https://pawamoy.github.io/posts/sunsetting-the-sponsorware-strategy
34. https://thenextweb.com/news/overcast-2s-new-business-model-is-a-popularity-litmus-test
35. https://marco.org/2016/09/
36. https://tally.so/help/remove-tally-branding
37. https://discord.botpress.com/t/23157840/why-forcing-powered-by-botpress-is-unfair-to-paying-users-a-
38. https://research.swtch.com/xz-timeline
39. https://openwall.com/lists/oss-security/2024/03/29/4
40. https://openjsf.org/blog/openssf-openjs-alert-social-engineering-takeovers
41. https://pawamoy.github.io/posts/the-insiders-journey
42. https://bestpractices.linuxfoundation.org/ip/contribution-mechanisms-cla.html
43. https://un.curl.dev/project/cla
44. https://experts.nau.edu/en/publications/a-systematic-literature-review-on-the-barriers-faced-by-newcomers/
45. https://github.com/kubernetes/community/blob/master/community-membership.md
46. https://kubernetes.io/docs/contribute/participate/roles-and-responsibilities
47. https://docs.github.com/en/actions/how-tos/manage-workflow-runs/approve-runs-from-forks
48. https://cisa.gov/news-events/alerts/2025/03/18/supply-chain-compromise-third-party-github-action-cve-2025-30066
49. https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target
50. https://www.ihk.de/berlin/Service-und-Beratung/recht_und_steuern/Steuern_und_Finanzen/kleinunternehmerregelung/
51. https://www.datev.de/web/de/berufsgruppenuebergreifend/nachrichten/praxis/neue-spielregeln-fuer-kleinunternehmer
52. https://polar.sh/features/merchant-of-record
53. https://www.ihk.de/stuttgart/fuer-unternehmen/recht-und-steuern/steuerrecht/umsatzsteuer-national/kleinunternehmerregelung-in-der-umsatzsteuer-1843632
54. https://www.accountable.de/blog/reverse-charge-verfahren-kleinunternehmer/
55. https://www.steuertipps.de/gesetze/estg/10b-steuerbeguenstigte-zwecke
56. https://www.finanzamt.nrw.de/influencer
57. https://www.existenzgruendungsportal.de/Redaktion/DE/BMWK-Infopool/Antworten/Gruendungsplanung/Freie-Berufe/beratende-Taetig/Software-Entwickler-und-IT-Berater-freiberufliche-oder-gewerbliche-Taetigkeit.html
58. https://www.it-recht-kanzlei.de/widerrufsrecht-digitale-inhalte-digitale-dienstleistungen.html
59. https://www.it-recht-kanzlei.de/lg-koeln-widerrufsrecht-verzicht-digitale-inhalte.html
60. https://polar.sh/legal/checkout-buyer-terms

All sources were read or seen in search results on 29 Nov 2026. These were not checked this session: Slack member limits, whether GitHub Sponsors still restricts one-time tiers, whether Polar revokes access by itself on a refund, and how Polar collects the withdrawal waiver.

## Robin's addition (29 Nov 2026, evening)

Robin suggested that €99 should bring three things: a name in the credits, Sokki never asking for support again, and maybe priority for features and bug fixes. Stufen 2 on the canvas now shows this.

- **Never asked again:** taken as proposed. It costs nothing: the milestone card is simply not shown to a supporter. Open: whether every paid tier gets it, since asking someone who paid €25 again could annoy them too.
- **Bug reports looked at first:** taken as proposed. It is a promise of attention, not of a fix. The closest precedent is elementary OS, where a sponsor buys at least an hour of investigation [29].
- **Feature priority:** not taken. It would bring back paying for votes (section 2). A solo developer also can't promise a fix by a date. Features stay at one supporter, one vote.

## Robin's decision (30 Nov 2026)

Robin: the top tier is **€39, not €99**, for "lifetime never being asked for another contribution" and a name in the credits. **No priority for bug reports** (and no feature priority). Stufen 2 on the canvas shows this.

- Robin wrote $39. The ladder is priced in euros everywhere else, so it is drawn as €39.
- Polar keeps about €3.20 of a €39 sale (5% + $0.50 + 1.5%, see `supporter-licence-2026-11.md`).
- This settles the earlier question: only the €39 tier stops donation requests; €10 and €25 supporters may still see the milestone card.
- Still open: GitHub or Discord for the community.

**Prices, later the same day:** Robin set the ladder to **€9.90 / €29 / €49** (line off / community / Patron; perks unchanged). Polar's fee (5% + $0.50 + 1.5%) takes about €1.10 of €9.90 (11%), €2.20 of €29 and €3.20 of €49. The €10-or-€20 question for the Sokki line is settled at €9.90.
