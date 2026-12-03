# Research: how apps like Sokki make money

**Date:** 26 Nov 2026.

**Task:** four research agents, each with its own question:
- How do local and open-source dictation apps make money?
- How do local and open-source meeting-notes apps make money?
- Which mechanics have earned solo open-source developers real money, with first-hand numbers?
- Which grants can a solo developer in Germany get?

A fifth agent wrote the full report. That report is not in the repo: it sits at `reports/How apps like Sokki make money.md`.

## Result

**Comparable apps charge for something next to the free app, not for the app itself:**
- **A signed build:** VoiceInk is GPL v3, and its ready build costs $25–49 once. That pays one full-time developer [1].
- **Cloud features:** Spokenly and OpenWhispr keep all local use free and charge $8–14 a month for cloud features [2][3].
- **Companies:** Superwhisper reports seven-figure revenue from paid plans [4]; Granola sells team plans [5].
- **Free, no direct income:** Handy, Sokki's upstream, is fully free and funded by four company sponsors. It has 40k stars and publishes no figures [6].

**Donations alone stay small:**
- Of 9,363 developers on GitHub Sponsors, only 39.5% had any sponsor, and the median among them was 2 [7].
- A sponsorship from an organisation averages about 15 times an individual one [8].
- Perks change the picture. Caleb Porzio went from about $40k to over $100k a year in 90 days with sponsor-only screencasts in a private repo [9].

**What failed:** in each case the line between free and paid moved after users had settled in.
- Screenpipe switched its licence late [10].
- Hyprnote put local features behind Pro [11].
- Buzz's paid build had fewer features than the free one [12].
- Krita's price rise in its app store was rolled back [13].

**Grants:** none of the open calls fits Sokki well.
- NLnet Restack offers €5–50k and closes on 3 Jan 2027, but excludes small generative-AI projects. Since 20 Oct 2026 it allows LLMs only read-only during development [14][15].
- The Prototype Fund bars "vibe coding". Sokki's class 03 application was stopped on 24 Nov 2026 [16].

**Ranked options for Sokki** (estimates, not forecasts):
1. Ko-fi tips, account-free and in euros, behind the milestone card: low effort.
2. GitHub Sponsors with a build-log tier that gives access to a private repo: medium effort, ongoing.
3. Company sponsors, once Sokki has traction.
4. A grant for a hand-written component that others can reuse.
5. Identical "supporter" copies in the app stores (Android first).
6. An organisation edition with paid support.
7. Optional hosted sync.

**Not recommended:** a paid-only build, Pro features behind a paywall, a later licence change, selling recordings.

## Sources

1. https://github.com/beingpax/VoiceInk · https://tryvoiceink.com/
2. https://spokenly.app/pricing
3. https://openwhispr.com/compare/voiceink
4. https://aiwiki.ai/wiki/superwhisper (quoting The Globe and Mail, May 2026)
5. https://www.granola.ai/pricing
6. https://github.com/cjpais/handy
7. https://ar5iv.arxiv.org/html/2202.05751
8. https://github.blog/open-source/maintainers/100-million-for-open-source-a-milestone-built-by-the-community/
9. https://calebporzio.com/i-just-hit-dollar-100000yr-on-github-sponsors-heres-how-i-did-it
10. https://hn.nuxt.dev/item/49024620
11. https://hn.svelte.dev/item/44725306
12. https://alternativeto.net/software/buzz-captions/about
13. https://krita.org/en/posts/2023/krita-in-stores-update/
14. https://nlnet.nl/restack/
15. https://nlnet.nl/news/2026/20261020-AI-policy.html
16. https://web.archive.org/web/20260723125027/https://www.prototypefund.de/en/blog/ai-at-prototype-fund

## Update, 2 Dec 2026: decisions and second research round

**Task:** Robin asked for every way Sokki could make money (store, downstream data and integrations, voice data), then reacted. Seven research agents in total, three in this round: voice-data revenue share, integration and affiliate programmes, a realism check of grants.

**Decided by Robin (2 Dec 2026):**
- **Product-led growth is the preference, not a ban.** Robin (2 Dec 2026): "Meine PRÄFERENZ ist product led growth. Wenn wir hier wirklich Kohle machen können, bin ich offen dafür! Also tritt mir da gerne in den Arsch." So: self-serve first (a company licence people buy themselves, Obsidian model), and any sales or B2B path that shows real money with numbers, sources and effort goes to Robin openly.
- **Grants: dropped** (Robin: only if really promising; they aren't, see below). Watch Mozilla's next local-AI round; add `funding.json` for FLOSS/fund once Sokki has real users.
- **Data and integrations: keep exploring.**
- **Supporter tiers: €15 Unterstützer / €29 Community (pre-selected) / €59 Förderer, one-time, sold through Paddle** (Apple Pay, Google Pay, PayPal). Ko-fi and Polar are dropped. This replaces rank 1 of the 26 Nov list and the earlier €10/€25/€39 and €9.90/€29/€49 ladders. Details and reasoning: `supporter-pricing-2026-12.md`, `frictionless-checkout-2026-12.md`.
- **Voice programme with 50% revenue share for users: open.** Robin's idea: members of the community tier opt in, Sokki sells their own voice data, they get 50%.

**Voice programme: result.**
- Cutting a user's own segments out of meetings is not viable as a first version. Diarization leaks other voices at overlaps. What the user says contains colleagues' and clients' names and company internals, which their consent can't cover. Employees can't license employer secrets (GeschGehG) [17]. Neon, a paid call-recording app, went offline after a data leak in Sep 2025 [18].
- Workable: prompted recordings (read sentences, answer set questions), and dictations after name scrubbing and a check by the user before each upload.
- Prices: ready-made conversational sets $60–95/h; German stock sets from $35/h; marketplaces from about $25/h [19][20]. German is not scarce: Shaip lists 16,905 h [21]. This corrects the 30 Nov report.
- Sales channel: Mozilla Data Collective, where the owner keeps 100% of the price; paid listings since 30 Jul 2026 [22]. Sales happen in pools of thousands of hours, often once.
- Estimate: about €0–5 per contributor per month at a 50% share. The value is the story, not the income.
- Conditions: explicit consent under GDPR Art. 9; on withdrawal, past sales stay lawful but data must be erased and buyers told (Art. 7(3), 17, 19). Sokki becomes a controller (DPIA, notice, buyer contracts with a deletion clause). Paddle, the merchant of record, pays out only to Sokki, and Polar forbids marketplaces and revenue share [23], so payouts to users need Stripe Connect with KYC per recipient [24]. Whether DAC7 platform reporting applies is unverified: probably not for existing data, possibly for recordings made on request. Tax adviser, Robin-only.

**Sales and B2B paths, re-checked (2 Dec 2026):**
- **Law firms: the strongest sales case.** 167,547 admitted lawyers in Germany on 1 Jan 2026 [38]. Dictation is daily work there, and firms pay for it: Philips SpeechLive's legal/professional AI bundle costs €49 per user per month in its 2026 introductory price, €68.80 from 2027 (Sweden page), A$70.90 in Australia [39][40]. A cloud provider that hears client secrets needs a § 43e BRAO confidentiality contract plus a GDPR processing agreement; whether a given cloud setup qualifies "cannot be answered" in general, says the BRAK [41][42]. Sokki processes on the Mac, so no provider gets access (our reading, to be confirmed by a lawyer). Scenario (estimate): a firm licence at €15 per seat per month; 0.1% of lawyers = 168 seats ≈ €30k a year, 1% ≈ €300k. Effort: dictation-device support (SpeechMike, foot pedal), a typist hand-off, export to law-firm software, and sales through trade fairs or dictation resellers. Cheap first test: a "Sokki für Kanzleien" page with an interest form at launch, and count sign-ups before building anything.
- **Works councils: weaker than reported on 30 Nov.** § 40(2) BetrVG gives the council a claim that the employer *provide* necessary IT, not money to buy it, and only as far as "erforderlich" [43]. With a free Sokki, a paid edition is hard to call necessary, and the employer's procurement is a sales cycle.
- **Team licence (self-serve):** the market evidence is still the largest: Otter $100M ARR, Fathom $30M, tl;dv ~$10M, all per seat (see the 30 Nov report). Fits product-led growth if checkout, invoice and licence keys are self-serve.

**Integrations: result.**
- A "Send to X" click from someone who already pays for X earns nothing (ClickUp excludes existing users explicitly [25]). Money comes only from "Connect X" for someone who doesn't have the tool yet, so a disclosed link belongs in the setup step.
- Self-serve programmes: Make 35% / 12 months [26], HubSpot 30% up to 12 months, 180-day cookie [27], Pipedrive 20–30% / 12 months [28], folk 30% / 24 months [29], Reclaim 25–40% [30], Readwise 33% [31], n8n 30% cloud only [32], Todoist up to 25%, Cal.com 20%. Notion is closed to new affiliates; Zapier, Linear, Obsidian and the LLM providers have no cash programme.
- Estimate: 10,000 users × 5% connect × 4% pay ≈ 20 customers ≈ $1,800 a year. CRM seats (HubSpot, Pipedrive) are the only lever to low five figures.
- Marketplace listings (HubSpot, Pipedrive, Zapier, Make, n8n) are free distribution, no revenue share: fits product-led growth. A paid default integration (Mozilla model) only works at browser scale: out.
- Risk: MIT forks can strip referral codes; no programme explicitly allows links in desktop apps, so check each one's terms.

**Grants: result.** Not realistic now.
- NLnet: "Work which is (mostly) generated by LLMs … is not eligible", and the policy is being tightened; about 10% acceptance (60 of 599); favours building blocks over apps [33][34].
- FLOSS/fund: "very new projects, or those with minimal usage, are not currently considered" [35].
- Mozilla Human-Scale AI (up to $500k, local AI) closed 20 Nov 2026 [36].
- Open Technology Fund: only for people under censorship or surveillance [37].
- Sovereign Tech Agency, GitHub funds, netidee, Media Lab Bayern: infrastructure only, Austrian residence, or deadline passed.

17. https://kanzlei-herfurtner.de/ki-trainingsdaten/
18. https://9to5mac.com/2025/09/25/viral-call-recording-app-taken-offline-after-exposing-call-recordings-transcripts-more/
19. https://www.spirelight.ai/guides/speech-data-collection-cost
20. https://www.speechdata.ai/blog/speech-data-collection-guide
21. https://www.shaip.com/offerings/speech-data-catalog/german-dataset/
22. https://www.mozillafoundation.org/en/meet-mozilla/press-center/mozilla-data-collective-launches
23. https://docs.polar.sh/merchant-of-record/acceptable-use
24. https://docs.stripe.com/docs/connect/identity-verification
25. https://clickup.com/affiliates
26. https://www.make.com/en/affiliate
27. https://www.hubspot.com/partners/affiliates
28. https://www.pipedrive.com/en/affiliate-partnership
29. https://market.partnerstack.com/page/folkapp
30. https://reclaim.ai/affiliate-program
31. https://docs.readwise.io/affiliates
32. https://n8n.io/affiliates
33. https://nlnet.nl/news/2026/20260903-call.html
34. https://nlnet.nl/news/2026/20260808-60-new-projects.html
35. https://floss.fund/faq/
36. https://www.mozillafoundation.org/de/meet-mozilla/press-center/mozilla-foundation-opens-funding-call-for-ai-built-around-communities/
37. https://www.opentech.fund/funds/internet-freedom-fund/
38. https://www.brak.de/fileadmin/04_fuer_journalisten/presseerklaerungen/2026-brak-pe-nr-7-Mitglieder-und-Fachanwaltsstatistik-zum-01.01.2026.pdf
39. https://www.speechlive.com/se/pricing-2/more-industries/
40. https://www.speechlive.com/au/pricing/
41. https://www.gesetze-im-internet.de/brao/__43e.html
42. https://WWW.BRAK.DE/fileadmin/service/publikationen/Handlungshinweise/Hinweise_zum_Umgang_mit_Office_365_Cloud_Stand_2023-01-18.pdf
43. https://www.haufe.de/id/beitrag/betriebsrat-5-kosten-der-betriebsratstaetigkeit-HI664524.html

## Update, 2 Dec 2026 (evening): voice data dropped, company licence, ad profile

**Task:** Robin (2 Dec 2026) dropped the voice-data programme ("zu aufwendig, zu wenig wert"), put partner links on the plan (board card `partner-links`), and asked two new questions: can companies be required to buy a licence by size band (e.g. €500 one-time), possibly detected by e-mail domain, or nudged to contribute with perks (company Slack, prioritised feedback)? And could Sokki derive an ad profile from what users work on and talk about, to show useful ads or sell the profile? Two research agents.

**Decided by Robin:** voice-data sale is out. Partner links and marketplace listings go into the plan.

**Mandatory company licence: not workable while Sokki is MIT.**
- Releases already out under MIT stay free for any use forever; only new own code could be relicensed, Handy's code stays MIT, and outside contributions stay MIT without a CLA [44][45]. Whether a stricter licence may cover the combined work is disputed (lawyer).
- Licences that would make company *users* pay (PolyForm Small Business: free under 100 people and $1M revenue [46]) are not open source; FSL/Fair Core only stop competitors [47].
- Terms on the official build only (VS Code model) are bypassed by a rebuilt fork, as VSCodium does [48].
- Precedents: Docker Desktop made companies with 250+ staff or $10M+ revenue pay; about 10% of users affected [49], revenue estimated from ~$11M to $135M a year 2020–22 [50], but Docker enforces sign-in [51]. Obsidian, the closest model, made its mandatory $50/user/year company licence optional on 20 Feb 2025 because it was "confusing and added unnecessary complexity"; over 10,000 organisations use it at work; buyers of 25+ seats are listed on its site [52]. Licence changes at HashiCorp, Redis and Elastic produced forks, and Redis and Elastic returned to AGPL [53][54].
- No published one-time fee per size band found; all precedents charge per seat per year.
- Detecting work use from calendar or mail domains on the device is legally untested (ePrivacy Art. 5(3) / § 25 TDDDG read broadly [55]) and clashes with the privacy story. Asking once ("Nutzt du Sokki für die Arbeit?") gets the same signal. Buyer e-mail domains from Paddle checkouts are data Sokki already has and may use to offer the company tier.
- Recommendation: a voluntary company tier, yearly, with perks (logo on the site, shared Slack channel, feedback calls, rollout help), plus an occasional friendly in-app reminder for people who said they use it at work (Sublime Text / WinRAR style). If payment must be forced later: a paid feature only companies need (admin, rollout), Sidekiq model. Robin decides.

**Ad profile from meeting content: recommended against, except on-device contextual tips.**
- Data from which health, politics etc. can be deduced is special-category data, and accepting terms is not consent (CJEU C-252/21) [56]; other meeting participants never consented; users can always object to marketing profiling (Art. 21) [57]. DSA ad-profiling bans don't apply to a desktop app, GDPR does [58].
- Fines for selling data: Avast/Jumpshot CZK 351M plus $16.5M FTC [59][60]; Grindr NOK 65M [61]; GoodRx $1.5M [62]. Backlash: Zoom's 2023 AI-training terms [63], Audacity telemetry 2021 → Tenacity fork [64], Mozilla dropping "we don't sell your data" in 2025 [65].
- Estimates for 10,000 active users: selling profiles ≈ €0 (no buyer at this scale); server-side profiled ads ≈ $600–900/month and breaks "nothing leaves your Mac"; on-device contextual tips (affiliate links matched locally to the meeting's tools, labelled, opt-out, never on health/politics/HR/legal content) ≈ $40–450/month. Reference CPMs: EthicalAds $2.00–2.75 [66], Carbon $1.50–2.30 [67]; Brave users report ~$1–2/month [68].
- Recommendation: no profile, no data sale. On-device contextual tips could later feed the partner-links card. Robin decides.

44. https://writing.kemitchell.com/2022/03/07/Switching-Open-Software-Terms
45. https://github.com/vcr/vcr/issues/804
46. https://polyformproject.org/licenses/small-business/1.0.0
47. https://blog.sentry.io/introducing-the-functional-source-license-freedom-without-free-riding
48. https://vscodium.com/
49. https://www.techtarget.com/news/Docker-Desktop-pricing-changes-in-bid-to-boost-revenue/862194/
50. https://sacra.com/p/docker-plg-pivot/
51. https://docs.docker.com/desktop/enterprise/enforce-sign-in/
52. https://obsidian.md/blog/free-for-work/
53. https://www.theregister.com/2025/05/01/redis_returns_to_open_source/
54. https://www.elastic.co/blog/elasticsearch-is-open-source-again
55. https://edpb.europa.eu/system/files/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf
56. https://dlapiper.com/insights/publications/2023/07/cjeus-landmark-decision-in-meta-vs-bundeskartellamt
57. https://gdpr-info.eu/art-21-gdpr/
58. https://dsa-observatory.eu/?p=2231
59. https://uoou.gov.cz/en/news/business-communication/czech-dpa-imposed-fine-of-351-million-czk-for-gdpr-infringement
60. https://www.ftc.gov/news-events/news/press-releases/2024/06/ftc-finalizes-order-avast-banning-it-selling-or-licensing-web-browsing-data-advertising-requiring-it
61. https://www.forbrukerradet.no/news-in-english/grindr-loses-appeal/
62. https://advocacy.consumerreports.org/press_release/goodrx-fined-1-5m-by-ftc-following-consumer-reports-investigation/
63. https://www.axios.com/2023/08/09/zooms-terms-service-changes-ai-fears
64. https://itsfoss.com/news/audacity-fiasco-fork/
65. https://techcrunch.com/2025/03/03/mozilla-rewrites-firefoxs-terms-of-use-after-user-backlash/
66. https://www.ethicalads.io/publishers/faq/
67. https://www.carbonads.net/join
68. https://community.brave.app/t/saoirays-discussion-about-rewards-payout-amounts/591472

## Update, 3 Dec 2026: decisions, law-firm market

**Decided by Robin (3 Dec 2026):**
- **Company tier: voluntary, yearly, with perks** (Slack channel, logo, rollout help, a rare reminder for people who said they use Sokki at work). No mandatory licence. Board card `firmenstufe`.
- **No advertising at all**, also no on-device contextual tips. Only the small Sokki line under summaries stays. Partner links in the "Connect" step (card `partner-links`) are unaffected.

**Law firms: market, features, switching.** Task: Robin asked what law firms' dictation tools do, what Sokki would need to serve them, and what makes them switch. One research agent.
- Prices today: Philips SpeechLive workflow €18.90/month, Legal Direct €43.80, AI Assistant €49 (2026 intro) → €68.80 from 2027, yearly billing [69]; Dragon Legal 16 €942 one-time, Windows only, Dragon for Mac discontinued 2018 [70][71]; DATEV HighSpeech from €1,910 [72]; OM System ODMS R8 €179.99 one-time [73]. Wolters Kluwer DictNow cloud "currently not usable in an Apple environment" [74]. Dragon Legal Anywhere end of sale 31 Dec 2026 is reported by partners only, unverified [75]. Mac competitors already targeting Dragon leavers: Voibe, Voicy.
- Expected features: SpeechMike/Digta handhelds and foot pedals; author → typist → review workflow; legal vocabulary, own word list, voice commands, typing at the cursor; AI drafts from dictation; Word/Outlook and firm-software integration; mobile app [69][76].
- Mac share: no German figure. US proxy: 8.1% of lawyers on Mac (15.5% of solos) in 2015 [77]; German desktop web traffic ~21% Mac [78]. DATEV and classic RA-MICRO are Windows-only. Working guess 5–15% of lawyers on Mac, mostly solos (unverified).
- Switching drivers: price (SpeechLive ~€525–825 per user per year), confidentiality (38.9% of firms not using AI name data protection [79]), Dragon leaving the desktop/Mac, 63.3% of German firms already use AI [79]. Barriers: Windows firm software, lack of knowledge (58.3%), integration (30.6%), existing devices and typist workflows, purchase through dictation dealers [79][80].
- Market: 167,547 lawyers, 138,420 with individual admission [81]; in the WK survey over half of respondents were solo lawyers.
- Gaps for firms of 1–10 lawyers, ranked: (1) German legal vocabulary and formatting (§, Abs., i.V.m., case numbers like "3 O 123/25", "neuer Absatz"), measured on a legal eval set, M; (2) a one-page confidentiality paper (no § 43e provider, no transfer abroad, no telemetry), reviewed by a lawyer, S; (3) Textbausteine, Word output and AI drafts (letter, file note), M; (4) SpeechMike/Digta button support, M; (5) typist hand-off with foot pedal, M–L; (6) client-meeting notes filed by case number, S–M; (7) iPhone dictation syncing without cloud, L; (8) Windows, L.
- Start segment: solo lawyers and firms of 1–3 on Mac without typists, using browser firm software (RA-MICRO Essentials, Kleos, Advolux), dictating straight into the document. Build 1–3 first.

69. https://www.speechlive.com/de/preise/
70. https://www.software-express.de/preislisten/nuance/nuance-14151/
71. https://www.macrumors.com/2018/10/24/nuance-discontinues-dragon-mac/
72. https://www.datev.de/web/de/marktplatz/highspeech-das-digitale-diktat
73. https://explore.omsystem.com/ie/en/odms-r8-single-license-for-dictation-module
74. https://www.wolterskluwer.com/de-de/solutions/legal-software/spracherkennung/it-environments
75. https://www.getvoibe.com/resources/dragon-professional-anywhere-end-of-life/
76. https://www.wolterskluwer.com/de-de/solutions/legal-software/spracherkennung/statt-tippen
77. https://www.americanbar.org/groups/law_practice/resources/tech-report/archive/solo-small-firm1/
78. https://gs.statcounter.com/os-market-share/desktop/germany
79. https://www.haufe.de/recht/kanzleimanagement/kleine-kanzleien-wollen-in-legal-tech-und-ki-investieren_222_673582.html
80. https://marketplace.stp.one/en/products/philips-speechlive-pro
81. https://www.beck-aktuell.de/rechtsbranche/anwaltschaft/zahl-anwaltskammern-mitgliederstatistik-2026-04-15

## Update, 3 Dec 2026 (afternoon): target segment

**Decided by Robin (3 Dec 2026):** the target is law firms that hold back on AI because of data protection ("Das hier! Lass uns das hier als target hernehmen").

**Is it a good segment? Assessment (estimates marked):**
- Size: 39% of lawyers name ethical and data-protection concerns as the biggest barrier to AI (Wolters Kluwer Future Ready Lawyer 2026, 810 lawyers incl. Germany) [82]; the German small-firm survey had 38.9% among firms not using AI [79]. Applied to 167,547 lawyers that is roughly 65,000 concerned lawyers; at a 5–15% Mac share about 3,000–10,000 reachable today (estimate). At €15 per seat per month and 5% uptake: about 150–500 seats, €27k–90k a year (estimate).
- Why it fits: the pain is a legal duty, not taste (§ 43e BRAO contract and § 203 StGB for any outside provider [41]); every competitor in the table above is cloud or Windows; price anchor €525–825 per user per year; Sokki already works fully offline.
- Risks: the claim "no § 43e contract needed" must be confirmed by a lawyer before any marketing; conservative buyers; Mac is a minority; legal-German recognition must be measured first.
- Same argument, larger pool (all bound by § 203 StGB): tax advisers, about 89,000 (BStBK; DATEV-heavy, so mostly Windows) [83]; psychotherapists, 41,937 in care at the end of 2025 [84]; doctors only with a medical-device check. Lawyers first, psychotherapists the most promising second (unverified Mac share).

82. https://www.wolterskluwer.com/de-de/news/wolters-kluwer-veroffentlicht-die-future-ready-lawyer-studie-2026
83. https://www.datev-magazin.de/nachrichten-steuern-recht/steuern/bstbk-veroeffentlicht-berufsstatistik-2024-139035
84. https://www.bundestag.de/presse/hib/kurzmeldungen-1161380
