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

## Update, 3 Dec 2026 (evening): all market segments, willingness to pay and pull

**Task:** Robin asked to write down all market segments and judge which have the highest willingness to pay (WTP) and, after Rob Snyder, the strongest pull. Three research agents: Snyder's framework, professions bound by confidentiality, all other segments.

**Snyder's PULL, in his words** [85][86][87]: demand is "an individual buyer applying force against their status quo"; pull is "a state of blocked demand": a **P**roject on the to-do list now, **U**navoidable right now, the options they **L**ook at, and those options **L**acking ("They LITERALLY CAN'T IMPLEMENT the other options"). He scores two things: how likely the project is the buyer's #1 priority now, and the magnitude of difference against their real options; plus "Can the person with the project buy?". WTP is "the first or second derivative of what demand really is" [88]. Test: pre-sell to five people.

**Rubric used (our interpretation):** Project, Unavoidable now, Force already applied (spend or hours today), Options lacking, Magnitude of difference for "local", Can buy alone. 1–5 each; scores below are judgement from the evidence, not measurements.

| Segment | Size (DE unless noted) | Pays today | P | U | Force | Lacking | Magnitude | Can buy | Pull sum |
|---|---|---|---|---|---|---|---|---|---|
| Psychotherapists | 41,937 [84] | duktus PRO €42/month [89] | 5 | 4 | 3 | 4 | 4 | 5 | **25** |
| Lawyers, privacy-concerned | 167,547, ~39% concerned [81][82] | Dragon/SpeechLive €25–69/month [69][90] | 4 | 3 | 4 | 2 | 3 | 5 | 21 |
| Developers voice-prompting AI agents | global, unknown | Wispr $12–15/month [91] | 3 | 3 | 4 | 3 | 3 | 5 | 21 |
| Doctors in practice | 122,903 incl. psychotherapists [92] | €59–999/month (Doctolib AI, Tandem, Nelly) [93][94] | 5 | 4 | 5 | 2 | 2 | 3 | 21 |
| Journalists, qualitative/UX researchers | unknown | mostly free (noScribe, aTrain) [95] | 5 | 4 | 2 | 4 | 2 | 4 | 21 |
| Accessibility (RSI, motor, dyslexia) | unknown | Dragon ~€999 (Windows) [96] | 5 | 5 | 4 | 3 | 2 | 2 | 21 |
| Employees banned from cloud notetakers | 33% of US workers' meetings had notetakers [97] | Granola/Otter/Fathom $8–34/user | 4 | 3 | 3 | 4 | 4 | 2 | 20 |
| Mac power users leaving Wispr/Superwhisper | MacWhisper 315k sales [98] | $12–15/month, $250 lifetime, €64 [91][99] | 2 | 2 | 5 | 2 | 3 | 5 | 19 |
| Strict-IT / EU-sovereignty companies | 78% of German firms fear US-cloud dependence [100] | Copilot/Teams licences | 3 | 3 | 3 | 4 | 4 | 1 | 18 |
| Public sector, defence, KRITIS | unknown | on-prem projects [101] | 3 | 3 | 2 | 5 | 4 | 1 | 18 |
| Notaries | ~6,350 [102] | unknown | – | – | – | – | – | – | n/a |
| Tax advisers | 88,995 [83] | DATEV ecosystem | 3 | 3 | 3 | 1 | 1 | 3 | 14 |
| Students, Linux users, podcasters, coaches | large / small | ~€0 | low | | | | | | low |

**WTP ranking (current spend per user):** doctors (€59–999/month) > strict-IT companies (budget, slow) > lawyers (€25–69) ≈ psychotherapists (€42) > Mac power users ($12–15 or $250 once) > developers > researchers, students (~€0).

**Pull ranking:** psychotherapists first. Their chamber's Feb 2026 guidance says cloud AI needs anonymisation or encryption and C5, while a local system needs no extra measures; any AI that listens in needs consent [103]. Most practices are solo and buy alone. Caveats: if Sokki drafts clinical content it moves towards MDR class IIa [103]; dictating notes after the session avoids recording patients; Mac share unknown.

**Correction to the lawyer case:** BRAK and DAV say cloud AI is allowed with a written confidentiality agreement [104]. For lawyers "local" is a preference, not a legal requirement, so their "Lacking" is weaker than assumed on 3 Dec. Doctors pay most but already accept certified cloud scribes (Tandem: MDR IIa, >10,000 facilities [105]), so their pull for Sokki is weak.

**Recommendation:** test psychotherapists first (dictated session notes and reports, no patient recording), lawyers second; keep Mac power users and developers as the broad self-serve base. Per Snyder, pre-sell to five people per segment before building. Robin decides.

85. https://thephysicsofstartups.substack.com/p/do-you-have-a-demand-problem
86. https://thephysicsofstartups.substack.com/p/the-pull-framework-in-detail
87. https://thephysicsofstartups.substack.com/p/demand-intensity
88. https://www.mckinsey.com/featured-insights/mckinsey-on-books/author-talks-why-founders-misunderstand-customer-demand
89. https://www.capterra.com/p/10036816/duktus-PRO/
90. https://usevoicy.com/de/blog/dragon-legal-kosten/
91. https://www.eesel.ai/blog/wispr-flow-pricing
92. https://www.kbv.de/presse/pressemitteilungen/2026/kritischer-trend-setzt-sich-fort-mehr-aerzte-und-trotzdem-weniger-zeit
93. https://medizinio.de/p/doctolib-praxissoftware
94. https://pabau.com/de/blog/nelly-preise/
95. https://www.hoc.kit.edu/downloads/Transkription_mit_KI.pdf
96. https://www.heise.de/download/specials/Spracherkennungssoftware-im-Vergleich-6201417
97. https://stacker.com/stories/business-economy/ai-notetakers-have-sat-1-3-us-workers-meetings-only-third-say-they-were
98. https://goodsnooze.gumroad.com/l/macwhisper
99. https://superwhisper.com/docs/billing/plans.md
100. https://www.computerwoche.de/article/4005857/bitkom-studie-cloud-boom-trifft-sicherheitsbedenken.html
101. https://media.frag-den-staat.de/files/foi/925259/anlage4-vorlagev-23-04-2024_geschwaerzt.pdf
102. https://www.lto.de/recht/nachrichten/n/erfolgreiche-verfassungsbeschwerde-beim-bverfg/print.html
103. https://api.bptk.de/uploads/bptk_praxisinfo_Administrative_KI_f7ee131776.pdf
104. https://www.otto-schmidt.de/blog/zkm-report/dav-liefert-orientierungshilfe-zum-ki-einsatz-in-der-anwaltschaft-ZKMR0001701.html
105. https://www.telekom.com/de/newsroom/aktuelles/medieninformationen/2026/10/telekom-investiert-in-tandem-health

## Update, 3 Dec 2026 (night): different approaches

**Task:** Robin asked for completely different monetisation approaches. One research agent.

- **Accredited AI-literacy courses (strongest new idea).** Since 1 Aug 2025 Art. 4 EU AI Act requires organisations that use AI to train their staff [106]. Lawyers need 15 h a year under § 15 FAO; live online seminars count, recordings only as self-study up to 5 h [107]; the Deutsches Anwaltsinstitut charged €275 for a 5-hour AI Act seminar [108]. Psychotherapy chambers accredit events on the organiser's application [109]; Hogrefe sells point-bearing webinars [110]. Doctors are crowded (Sanofi gives an AI course away). Estimate: 20 participants × €150 ≈ €3k per webinar. Unverified: whether a vendor may present its own product in an accredited course.
- **Workshops and consulting days by the founder:** about €800–1,800 a day in Germany (second-hand figures) [111]. Quick money, costs time.
- **Setapp:** pays 70% of subscription revenue split by usage, plus 20% referral [112]. Unverified whether it accepts a free MIT app (30 Nov report expected no).
- **Compliance pack** (DPIA, records of processing, staff notice): templates sell at €50–425 through trusted brands (Advisera, DATEV) [113][114], but standalone Gumroad packs show no sales. Better as a bonus in courses or the supporter licence; check the RDG (unlicensed legal advice) first.
- **Self-hosted admin server (open core),** customer-run so no running cost: Bitwarden $6, GitLab $29 per user per month self-managed [115][116]. High effort; only once 3+ organisations ask.
- **Not realistic:** OEM bundling with microphones (no third-party per-unit deal found), a sponsored default model (no precedent; AMD–LM Studio is technical only [117]), crypto/retro public-goods funding (crypto-focused, grant-like) [118], newsletter/course income before an audience exists [119]. Acquisition stays an exit option (ggml joined Hugging Face in Feb 2026 [120]).

106. https://www.iww.de/aaz/recht/veranstaltungshinweis-ki-kompetenz-nach-art-4-eu-ki-verordnung-erwerben-online-schulung-fuer-arztpraxen-und-zahnarztpraxen-n173313
107. https://lxgesetze.de/fao/15
108. https://assets-eur.mkt.dynamics.com/14d2aa57-4f20-4812-8765-3c93981aef8c/digitalassets/docs/966a8afb-e502-ef11-9f89-000d3abce95f
109. https://www.ptk-bayern.de/ptk/web.nsf/gfx/med_fdih-blvbkl_cc360/$file/Fortbildungsordnung_PTK%20Bayern.pdf
110. https://www.hogrefe.com/de/academy/continuing-education
111. https://nordflux.de/wissen/was-kostet-ki-beratung
112. https://docs.setapp.com/docs/distributing-revenue
113. https://advisera.com/de/?p=87295
114. https://www.datev.de/web/de/shop/produkt-details/datenschutzmanagement-das-vorlagenpaket-77998
115. https://bitwarden.com/pricing.md
116. https://about.gitlab.com/pricing/self-managed
117. https://www.amd.com/en/ecosystem/isv/consumer-partners/lm-studio.html
118. https://gitcoin.co/blog/overview-of-gg23-rounds
119. https://www.paved.com/blog/newsletter-sponsorship-rates/
120. https://simonwillison.net/2026/Feb/20/ggmlai-joins-hugging-face/

## Update, 3 Dec 2026 (late): training direction, compliance pack, licence

**Decided by Robin (3 Dec 2026):**
- **Staff training for law firms and practices: yes**, and it may cost his time. Sokki is the door opener to sell AI workflows (consulting) and to collect ideas from this crowd. Board card `schulungen`.
- **Admin server:** also fine as a hosted service in Germany, not only self-hosted (customer pays, so running costs are covered).

**Setapp:** a Mac app subscription by MacPaw, about $9.99/month for 250+ apps [121]; developers get 70% of revenue split by usage [112].

**Compliance pack, detail:** a DPIA (Art. 35 GDPR) pre-filled for local processing, a records-of-processing entry (Art. 30), client/patient information (Art. 13), a recording consent form (§ 201 StGB), an internal AI policy plus an Art. 4 AI Act training record, a technical fact sheet (no network, file locations, deletion). Form-style documents are not legal services under the RDG: the BGH allowed the Smartlaw contract generator because it does not act in a concrete individual case (I ZR 113/20, 9 Sep 2021) [122]. Idea: Sokki could generate the fact sheet and DPIA draft itself from its own settings.

**Licence: stay MIT, register the trademark (recommendation, Robin decides).**
- GPL-3.0 does not stop selling: "the GPL allows everyone to do this" [123]. It only forces anyone who distributes a modified version to publish its source, so it blocks closed apps from taking Sokki code. AGPL adds nothing for a desktop app.
- Relicensing: Handy's MIT code may sit inside a GPL work but stays MIT; Robin's own code can go GPL from a version on; outside contributions without a CLA need consent or a lawyer's view; every earlier MIT release stays forkable [124].
- Licences that forbid competitors (FSL, PolyForm Shield, BSL, Commons Clause) are not open source [125][126]; HashiCorp→OpenTofu and Redis→Valkey show the cost [127][128]; Homebrew core requires a DFSG licence [129].
- Mac App Store vs GPL: VLC was pulled in 2011 [130]; workable only with a Signal-style App Store exception [131].
- Trademark is what stops others selling under the name: DPMA €290 online for up to 3 classes [132], EUIPO €850 for one class [133]; precedents Firefox/Iceweasel, VS Code/VSCodium, Rust trademark policy [134][135]. Filing and paying is Robin-only.

121. https://setapp.com/app-reviews/setapp-pricing-explained
122. https://www.lto.de/recht/juristen/b/bgh-urteil-izr11320-vertragsgenerator-smartlaw-keine-unzulaessige-rechtsdienstleistung-rak-hamburg-rdg-legal-tech
123. https://www.gnu.org/licenses/gpl-faq.en.html
124. https://en.wikipedia.org/wiki/Relicensing
125. https://fsl.software/
126. https://polyformproject.org/licenses/shield/1.0.0
127. https://www.linuxfoundation.org/press/announcing-opentofu
128. https://www.theregister.com/2025/05/01/redis_returns_to_open_source/
129. https://docs.brew.sh/License-Guidelines
130. https://thenextweb.com/news/apple-officially-pulls-vlc-from-the-app-store
131. https://scancode-licensedb.aboutcode.org/signal-gpl-3.0-exception.html
132. https://www.dpma.de/en/service/fees/trade-mark-fees
133. https://www.citma.org.uk/trade-marks-ip/how-to-get-a-trade-mark/registries/eu-intellectual-property-office.html
134. https://en.wikipedia.org/wiki/Debian%E2%80%93Mozilla_trademark_dispute
135. https://rustfoundation.org/policy/rust-trademark-policy

## Update, 3 Dec 2026 (late night): first segment, inbound plan, four more ideas

**Decided by Robin (3 Dec 2026):** stay MIT; register the "Sokki" trademark once usage is clearly there. He prefers inbound over direct outreach and little money up front; time is fine.

**Which segment is approachable without outreach: psychotherapists (assessment).**
- One hub: the DPtV has 40,435 members [136]; its magazine prints 18,500 copies (a full-page ad costs €4,150, too much for now) [137].
- Allies: a Mannheim group published fully local transcription and summaries of therapy sessions on a MacBook Pro M1 Max (*Verhaltenstherapie* 36(2), 2026) [138].
- Search results are held by cloud and English-origin tools (duktus, DokuDachs from €44, VIA, Sonix); "local only" is barely covered [139].
- Mac share: 11% run practice software on a Mac, 86% on Windows (DPtV survey 2024, ~2,766 respondents) [140]; about 4,600 Mac practices (estimate, undercounts Mac owners).
- Risks: an outsider needs a therapist advisor for credibility; position Sokki as dictation and transcription, not diagnosis (MDR, AI Act high-risk duties from 2 Aug 2026 [103]).
- Lawyers: scattered (no hub like DPtV; the Legal Tech Verband has 196 mostly vendor members [141]); "Mac dictation for lawyers" is held by Voicy, LumeVoice, Yaps, Voibe [142]; privacy pull weak. beck-aktuell requires guest articles not written or edited with AI [143].

**Correction on training as a hook:** Art. 4 AI Act carries no fine [144], and the Digital Omnibus softened it to "support" AI literacy [145]. Training still sells (DAI €499 per module, WBS €1,190 for up to 10 staff [146][147]), but the legal duty is a weak hook. CPD hours for Fachanwälte must be in their own field, so a general AI course probably doesn't count (unconfirmed) [148].

**Inbound plan for psychotherapists (4–6 weeks, ~€0):** a German page and a free PDF checklist that maps the BPtK guidance point by point to "nothing leaves the Mac"; free Capterra/GetApp listings (Mac therapy category) [149]; 3–5 German long-tail articles after a Keyword Planner check; one email to the Mannheim authors asking for a therapist advisor; a free 60-minute webinar with a therapist co-presenter, accredited by a chamber (NRW charges no fee for free events, rules from 2003) [150]; pitch a practice article to *Psychotherapie Aktuell* or the Psychotherapeutenjournal. Lawyers: one page "Dragon for Mac replacement, local", Capterra, one pitch to LTO; then watch sign-ups.

**Four more ideas, ranked:**
1. Fixed-price remote setup (~€490): comparable M365 quick-starts €119–1,562 [151]; about 30% of doctors use private AI tools for documentation for lack of suitable ones [152]. No upfront cost, teaches the market; costs time.
2. Associations: they rarely buy software for members (DAV's verified deal is insurance [153]); the model is vendor-paid discounts. Realistic as paid or free member webinars (€500–2,000 estimate) and a channel for setup.
3. Engine licensing to vertical software: the gap is mostly closed (RA-MICRO ships Dragon for DictaNet [154], Wolters Kluwer DictNow, medatixx x.scribe with Corti [155], Doctolib, Epikur); MIT makes a royalty weak; WhisperKit Pro lists $0.30–0.42 per device per month with a 1,000-device minimum [156]. At most one integration/support deal.
4. Certified partner programme: needs platform demand first (HubSpot $400/month, Notion revenue tiers, DATEV per-click) [157][158]; premature.

136. https://www.lobbyregister.bundestag.de/media/fb/f5/788163/Lobbyregister-Registereintraege-Detailansicht-R001553-2026-06-30_10-08-22.pdf
137. https://www.dptv.de/fileadmin/Redaktion/Bilder_und_Dokumente/Wissensdatenbank_oeffentlich/Psychotherapie_Aktuell/2026/Mediadaten_Psychotherapie_Aktuell_2026.pdf
138. https://karger.com/ver/article-split/36/2/91/939843/Language-Model-bitte-zum-Diktat-Transkription
139. https://www.capterra.com.de/software/1087204/DokuDachs
140. https://dptv.de/fileadmin/Redaktion/Bilder_und_Dokumente/Wissensdatenbank_oeffentlich/Umfragen/DPtV_Umfrage_TI-PVS_2024.pdf
141. https://www.lobbyregister.bundestag.de/media/99/82/564735/Lobbyregister-Registereintraege-Detailansicht-R000237-2025-06-30_15-20-41.pdf
142. https://usevoicy.com/de/blog/beste-spracherkennung-software-fuer-anwaelte
143. https://www.beck-aktuell.de/kontakt-hinweise-fuer-autorinnen-und-autoren
144. https://www.ki-syndikat.de/fuer-unternehmen/ki-kompetenz-pflicht/
145. https://consulting.tuv.com/aktuelles/ki-im-fokus/ki-kompetenz-art-4-eu-ai-act
146. https://anwaltspraxis-magazin.de/?p=38905
147. https://www.wbs.legal/ki-pakete/
148. https://rak-hamburg.de/mitglieder/fachanwaltschaft/fortbildung-15fao
149. https://www.capterra.com.de/directory/32705/therapy/deployment-options/mac/software
150. https://www.ptk-nrw.de/fileadmin/user_upload/downloads/04_psychotherapeuten/fortbildung/Informationen_Kat_E_03-2021.pdf
151. https://marketplace.microsoft.com/en-gb/product/tecnetworksgmbh1580891005248.tn_tenantsetup
152. https://www.zwp-online.info/zwpnews/dental-news/branchenmeldungen/digital-health-report-50-prozent-der-arztinnen-greifen-zu-privaten-ki-tools
153. https://www.cash-online.de/a/sonderkonditionen-fuer-anwaelte-rahmenvertrag-zwischen-deutscher-anwaltverein-und-hdi-629154/
154. https://voice-lab.dictanet.com/downloads/Kurzreferenz%2016.pdf
155. https://web-api-01.medatixx.de/fileadmin/user_upload/Aktuelles_Thema/20260414_PM_x.scribe/20260414_PM_xscribe-Corti.pdf
156. https://www.argmaxinc.com/pricing
157. https://www.hubspot.com/solutions-partners-tiers-and-benefits-2026?swcfpc=1
158. https://www.datev.de/web/de/berufsgruppenuebergreifend/ueber-datev/portfolio/oekosystem/partnering/datev-marktplatz/faq-fuer-softwarehersteller

## Decision, 3 Dec 2026: go

Robin (3 Dec 2026): "Mega, alles festhalten. Sollten wir zeitnah so angehen!!" Agreed plan:
- **First segment: psychotherapists**, reached inbound: a German page and a free BPtK-based checklist, 3–5 articles, free Capterra/GetApp listings (account: Robin), one email to the Mannheim group asking for a therapist advisor (draft by an agent, sent by Robin), a free accredited webinar with a therapist co-presenter, a practice article pitch to *Psychotherapie Aktuell*. Positioning: dictation and transcription, not diagnosis. Board card `psychotherapie`.
- **Lawyers on the side:** one page "Dragon replacement for Mac, local" plus Capterra; watch sign-ups.
- **Fixed-price remote setup (~€490)** for practices and firms. Board card `einrichtung-festpreis`.
- **Training and AI-workflow consulting** with Sokki as the door opener (card `schulungen`); **voluntary company tier** (card `firmenstufe`); **partner links** (card `partner-links`).
- Stays as decided: MIT licence, trademark once usage is clear; supporter tiers €15/€29/€59 via Paddle; no ads, no data sale, no voice-data programme, no grants.

## Update, 25 Dec 2026: open base, paid application; ranking after Windows

**Task:** Robin (25 Dec 2026): which open source models fit Sokki and still earn money? His idea: the base stays open source, money only comes from certain applications, such as lawyers. Two research agents (open core with a paid vertical; which professions pay), key pages re-read. Nothing decided yet.

**Result**
- **The idea fits, lawyers are not the best first test.** Judgement, 1–5 each for duty to write, confidentiality, buys alone, weak tools, spend: psychotherapists 22, expert witnesses (Sachverständige, new) 22, lawyers 19, municipal councils 18, professional guardians 18, insurance brokers 18. Therapists and experts share one feature: dictate, get a structured report as a Word file, offline.
- **Dictation alone no longer sells.** Claude's desktop app dictates into other apps on Mac, Windows and Linux, Free plan included (beta, 17 Dec) [159]; Google AI Edge Eloquent is free, offline and knows German [160]. For lawyers, Linguatec Voice Pro Dictate runs offline on Windows with legal vocabulary for €499 once [161]; Weesper costs €45 a year or €99 once [162].
- **Correction:** "38.9% of firms not using AI name data protection" [79] is about 14 people (99 German respondents, 63.3% already use AI). It can't carry a market size; the 65,000 "concerned lawyers" of 3 Dec is not supported.
- **Therapists:** AI add-ons cost €39 a month (Smarty) [163], and Epikur includes its AI package free until the end of 2027 [164], so prices are falling. The BPtK asks for no extra encryption or anonymisation on on-premise AI [103].
- **Experts:** car assessors pay €99 a month plus €30 per extra user (autoiXpert) [165]; courts reimburse typing at €0.90–1.50 per started 1,000 keystrokes [166]. The IHK guidance allows AI only for subordinate help and warns against confidential data in browser AI [167]: sell dictation and structure, not judgement.
- **Dragon Legal Anywhere:** a reseller gives end of sale 31 Dec 2026 and end of life 31 Dec 2027, on-premise included [168]. No notice from the vendor found.
- **Precedents:** j-lawyer.org, German open source law-firm software, is free and sells hosting (€60 per lawyer, €40 per staff member a month), setup and templates [169]; revenue not public. No open source speech app was found that publishes income from a vertical edition; Meetily sells lawyers its normal Pro plan [170]. WZ-IT offers law firms an optional €990 setup package [171].

**What the licence allows** (GPL FAQ [123]; not legal advice)

| Option | Allowed? |
|---|---|
| Data packs (vocabulary, templates) under own terms | yes, if plain data and own work; check where the lexicons come from |
| Separate closed program or server over CLI, HTTP or MCP | yes, at arm's length |
| Closed module linked into the app | no, while `sokki-typos` / `sokki-autocorrect` (GPL-3.0) are linked, on Windows as well |
| Paid signed build | yes, but buyers may pass it on |
| Setup, support, warranty | yes (GPLv3 § 4) |

`crates/sokki-engine` and `crates/sokki` link no GPL crate. `LICENSE` names only the Mac app as GPL-3.0; the Windows app links the same crates.

**Recommendation (Robin decides):**
1. Report pack with care: app stays free, setup €490 once, care about €360 a year (templates kept current, tested updates, one contact). Prices are guesses to pre-sell. sokki.org/facts promises "no paid tier": sell the service, not the app.
2. A half-day training as a quick test of willingness to pay.
3. A server for the whole firm only after three deposits.

**Correction to the pre-sale goal:** Y Combinator's funnel turns 10 demos into 2 customers [172], so five pre-sales need about 25 conversations, not 10. Stop if 25 conversations per group bring fewer than three paying customers.

159. https://claude.com/changelog/dictate-with-quick-write
160. https://apps.apple.com/app/id6756505519
161. https://www.linguatec.de/spracherkennung/voice-pro-dictate-diktiersoftware/
162. https://weesperneonflow.ai/de/diktat-fuer-anwaelte/
163. https://smarty-online.de/wp-content/uploads/Preisliste_Psychotherapie_online.pdf
164. https://www.epikur.de/e-therapie-online/
165. https://www.autoixpert.de/preise
166. https://www.gesetze-im-internet.de/jveg/__12.html
167. https://svv.ihk.de/blueprint/servlet/resource/blob/7105236/abccc01de9938b8bb0f1211ec892b43b/ki-handreichung-data.pdf
168. https://www.thax.de/dragon-anywhere-abkuendigung/
169. https://j-lawyer.cloud/preise/j-lawyer-cloud-saas/
170. https://meetily.ai/use-cases/legal
171. https://wz-it.com/ki/ai-platform/law-firms/
172. https://www.youtube.com/watch?v=hyYCn_kAngI&t=850s
