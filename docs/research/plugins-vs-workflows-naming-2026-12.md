# Workflows, Skills or Plugins: what to call what (December 2026)

**Decided 9 Dec 2026: no plugins.** Robin: "top – dann haben wir einen
ganzen Arm an Features gekillt". No Plugins block, no plugin library, no
News or Produkte inside Sokki; Workflows ("Neuer Workflow" from a
sentence), the CLI, MCP and the Claude skill are how Sokki is extended.
The reasons are in the last section. Everything below is the history that
led there; the News findings (full sources, summary format G) stay useful
for anyone running news as their own agent.

## 7 Dec 2026: one concept or two, and their names

**Task** (Robin, session "Idee: Persönlichkeit, Workflows & Community-Skills"):
"Workflows" doesn't make him think of news that fit his work; "Skill" or
"Plugin" sounds better, and plugins show in the sidebar, workflows don't.
Is it only the name? Research it, question it, and define the concepts so
they are as intuitive as possible.

### What other products do

The split most products make is not by trigger (event vs. schedule) but by
**what the user sees**: something that acts in the background, or something
that has its own place to look at.

| Product | Acts in the background | Has its own place | Package / install unit |
|---|---|---|---|
| Slack | Workflows (no App Home) | Apps (App Home, "Apps" in the sidebar) | Workflows are a subset of apps |
| Apple Shortcuts | Automation tab: a shortcut with a trigger | Shortcuts you start by hand | Shortcut |
| Claude Code | Hooks (always run) | Skills (instructions for the agent, no UI) | Plugin: bundles skills, hooks, agents, MCP |
| Raycast | | Commands | Extension: bundles commands; Store |
| Obsidian | | Plugins often add a sidebar tab | Core plugins (built in, can be turned off) and community plugins |
| ChatGPT | | Apps: directory, Settings > Apps, "Apps" in the sidebar | App |
| Notion | Custom Agents run on triggers or schedules | "Agents" section in the sidebar | Agent |
| Granola | (no automatic runs found; Zapier as workaround) | Recipes: reusable prompts, own tab in the sidebar, Discover tab | Recipe, shared by link |
| Fireflies | | "AI Apps", 200+, own ones possible | App |

Robin's intuition matches Slack almost exactly: workflows run, apps have a
home and sit in the sidebar, and an app can bring workflow steps.

### Why not "Skill"

- Sokki already ships a Claude skill, `docs/skills/sokki`, which lets Claude
  Code read your meetings. Two meanings of one word inside Sokki.
- In Claude's world a skill is instructions for an agent with no UI of its
  own; a page with news is the opposite.
- NN/g: use the words users already know, and don't coin new ones for
  known things (vocabulary inflation). "Plugin" is the known word for
  "something I add to an app"; Obsidian even uses it for built-in parts
  ("core plugins").

### Result: the definition (proposal)

- **Plugin** is the one thing you install, share, build and remove. A
  plugin brings a **page** (it then appears in the sidebar under
  "Plugins"), **steps** (they appear on the Workflows page), or both.
  Examples: News = page + a step at 7:00; Coach = page + two scheduled
  steps; "Aufgaben nach Linear" = one step, no page.
- **Workflows** stays the page that answers "what does Sokki do by itself,
  and when?": every step with its switch, grouped by when it runs, each
  marked with the plugin it comes from. Sokki's own steps (Notiz fertig,
  An alle mailen) and hooks.toml hooks stay here too.
- Sokki's own plugins (Coach, News) are plugins "von Sokki", like
  Obsidian's core plugins: on by default, can be turned off. That also
  fills the plugin list on day one.
- Switching off happens in one place per question: a plugin on the Plugins
  page (removes its page and its steps), a single step on Workflows.

Open risk: two pages (Plugins, Workflows) where people might look for the
same switch. Check with 5 people before building (NN/g: learn terms from
users): "Where would you turn off the morning news?"

### Sources

- Slack: [Comparing workflows and apps](https://docs.slack.dev/workflows/comparing-workflows-apps), [App Home](https://docs.slack.dev/surfaces/app-home.md), [Apps and workflows](https://slack.com/intl/en-de/resources/using-slack/apps-and-workflows)
- Apple: [Add automations to Shortcuts](https://support.apple.com/guide/shortcuts/apdfbdbd7123/)
- Claude Code: [Features overview](https://code.claude.com/docs/en/features-overview), [Plugins reference](https://code.claude.com/docs/en/plugins-reference)
- Raycast: [Terminology](https://developers.raycast.com/information/terminology), [Extensions](https://manual.raycast.com/extensions)
- Obsidian: [Core plugins](https://obsidian.md/help/Plugins/Core%20plugins), [Sidebar](https://obsidian.md/help/sidebar)
- OpenAI: [Introducing apps in ChatGPT](https://openai.com/index/introducing-apps-in-chatgpt/), [Apps in ChatGPT](https://help.openai.com/en/articles/11487775)
- Notion: [What are Custom Agents?](https://www.notion.com/help/custom-agent)
- Granola: [Recipes](https://docs.granola.ai/help-center/getting-more-from-your-notes/recipes), [Introducing Recipes](https://www.granola.ai/blog/say-hello-to-recipes)
- Fireflies: [Introducing Fireflies AI Apps](https://fireflies.ai/blog/introducing-fireflies-ai-apps)
- NN/g: [Match between system and the real world](https://www.nngroup.com/articles/match-system-real-world/), [Technical jargon](https://www.nngroup.com/articles/technical-jargon/), [UX vocabulary inflation](https://www.nngroup.com/videos/ux-vocabulary-inflation/)

## 7 Dec 2026: decided

Robin: "Plugins also." The term is **Plugins**; "Skills" is dropped. The
four sidebar versions with a "Workflows" block (WF-A…D on the design
canvas) were deleted, because that block no longer exists. Next drafts: the
plugin library (4 versions) and the News plugin page (4 versions). The
sidebar follows the "Sidebar kompakter" session (top: Suche, Meetings,
Notizen, Workflows; then the collapsible Plugins block with Coach and News;
then Wörterbuch, Einstellungen, Modelle).

## 7 Dec 2026: library D, News without quotes, a Produkte plugin

**Task** (Robin): library version D it is. Rework the News page after the
example of a tech news reader with TLDRs (he remembered one advertised on
Fireship; the match is daily.dev); no quotes from meetings, just the topics
from work. New plugin idea: products that might solve problems raised in
meetings, ideally with affiliate links. "Das soll richtig cool aussehen."

**Result**

- Library: D (grouped "Mit eigener Seite" / "Nur im Hintergrund"); A–C
  deleted from the canvas. Sidebar matches the built "Seitenleiste
  kompakter" (Einstellungen, Modelle, Wörterbuch), plus the Plugins block.
- daily.dev groups each article into one card with a short summary
  ("TLDR"), offers card or list layout, and builds custom feeds from tags.
  The News drafts take that over: TLDR on every card, the topics from the
  week's meetings are the filter. Quotes are gone.
- Produkte: a separate plugin with its own page. The problem is shown as a
  topic ("Weeklies dauern zu lang, kam in 3 Meetings vor"), never as a
  quote.
- Affiliate links in Germany need a text label at the link when the
  commercial nature isn't obvious (§ 5a Abs. 4 UWG, § 6 Abs. 1 Nr. 1 DDG);
  LG Berlin II (31 Jan 2025, 102 O 27/24) found a shopping-cart icon
  insufficient; OLG München (30 Oct 2025, 29 U 2633/24 e) requires it on
  teasers too. Drafts put "Anzeige" on every card and say the order never
  depends on commission. Lawyer check before launch.
- B2B software affiliate programs mostly run on PartnerStack; typical terms
  15–40 % recurring, often limited to 6–12 months (vendor sources).

**Sources**

- daily.dev: [Content types](https://docs.daily.dev/docs/key-features/content-types), [Docs](https://docs.daily.dev/), [README](https://raw.githubusercontent.com/dailydotdev/daily/master/README.md)
- Affiliate labelling: [IT-Recht Kanzlei](https://www.it-recht-kanzlei.de/affiliate-links-korrekte-kennzeichnung.html), [LG Berlin II, shopping-cart icon](https://www.it-recht-kanzlei.de/lgberlin-affiliate-einkaufswagen.html), [OLG München, teasers](https://www.ra-plutte.de/olg-muenchen-werbekennzeichnung-online-teaser/amp/), [Rose & Partner](https://www.rosepartner.de/blog/werbung-mit-affiliate-links-richtig-kennzeichnen.html)
- Programs: [PartnerStack marketplace](https://market.partnerstack.com), [Rewardful: PartnerStack vs Impact vs Everflow](https://rewardful.com/articles/partnerstack-vs-impact-vs-everflow), [Salesforge: SaaS affiliate programs](https://www.salesforge.ai/blog/saas-affiliate-programs)

## 7 Dec 2026: News on real data, prompt v1 → v2, feedback

**Task** (Robin): News version A. The example TLDRs were "generischer
garbage": pull real news the way they would be made for him, with real
TLDRs, and tune the prompt. How does a person say "good" or "bad", and what
follows from it? The same for Produkte.

**How it ran** (the pipeline the plugin would run):

1. Topics: summaries and decisions of the last 7 days' meetings (20
   meetings, about 35,000 characters), read locally with `sokki get`. The
   person's Sokki uses `meetings.llm_provider = claude_cli` (Sonnet), so the
   topic prompt ran on Sonnet; `sokki ask` failed because the set Ollama
   model wasn't installed. Result: 6 topics, all public search terms (no
   people, customers or internal projects).
2. News: Sonnet via `claude -p` with WebSearch and WebFetch, only the 6
   topics as input. About 2.5 minutes per run.
3. Check: a separate agent opened every article and compared each TLDR
   line with it.

**Prompt v1 → v2** (results, no topic names: they are private):

| | v1 | v2 |
|---|---|---|
| Items | 4, 2 of them on one topic | 5, one per topic (1 topic: nothing new) |
| First TLDR line without the title | 1 of 4 said only "es" | all name the thing |
| Press release via a re-posting portal | 1 | 0 |
| Lines checked against the article | – | 12 of 12 supported (4 articles); 1 article not readable by the checker (JS page) |

v2 changes: one item per topic before a second; first line names the
subject and stands alone; press releases only from the company's own
site; reading time from article length. Open: the headless run appended
prose after the JSON (strip it, or ask for JSON only via an output
schema); some lines run past 90 characters.

**Feedback** (4 versions on the canvas; A recommended): thumbs up/down on
every card, reason optional. What each click does, shown on a page "Was
News von dir gelernt hat" and fed back into the prompt's slots:

- Good → topic "Mehr" (up to 2 items instead of 1).
- Bad without reason → fewer items like it.
- "Thema interessiert mich nicht" → topic "Weniger"; twice → "Aus".
- "Quelle ist schlecht" → source blocked.
- "Kannte ich schon" → only new things on that topic.
- "TLDR ist schlecht" → a wish for the TLDRs, sent with every run.

Produkte: "Passt nicht" with reasons: "Brauche ich nicht" (product never
again), "Habe schon was" (Sokki notes the tool, no more for that problem),
"Zu teuer" (free and cheap first), "Problem ist gelöst" (problem goes). A
week after "Ansehen" it asks once whether it helped; yes ends the
alternatives.

### Prompt (topics, v1, unchanged)

```
Unten stehen die Zusammenfassungen meiner Meetings der letzten 7 Tage.

Finde 4 bis 6 Themen, zu denen es Nachrichten im Web geben könnte, die mir bei der Arbeit helfen: Technologien, Produkte, Märkte, Gesetze, Methoden, Branchen.

Regeln:
- Jedes Thema ist eine Suchanfrage von 2 bis 5 Wörtern, die ein Fremder in eine Nachrichtensuche tippen würde.
- Nie Namen von Personen, Kunden, Firmen meiner Kollegen oder internen Projekten. Öffentliche Produkte und Technologien sind erlaubt (z. B. „Whisper“, „Meta Ads“).
- Keine Themen, die nur intern sind (Urlaub, Termine, Teamorganisation).
- Wichtiger ist, was in mehreren Meetings vorkam.

Antworte nur mit einer JSON-Liste, ein Objekt pro Thema:
[{"thema": "kurzer Name, 1–3 Wörter", "suche": "Suchanfrage", "meetings": Anzahl der Meetings, in denen es vorkam}]
```

### Prompt v2 (news)

```
Du schreibst die News-Seite einer Person für heute. Ihre Themen aus der Arbeit dieser Woche (JSON): {THEMEN}

Was sie bisher gesagt hat:
- Mehr davon: {MEHR}
- Weniger davon: {WENIGER}
- Gesperrte Quellen: {GESPERRT}
- Schon gelesen (nicht wiederholen): {GELESEN}

1. Suche pro Thema im Web nach Meldungen der letzten 7 Tage. Öffne jeden Artikel und prüfe das Datum. Bevorzuge Primärquellen (Hersteller, Behörde, Studie) und Fachpresse. Eine Pressemitteilung nur von der Seite der Firma selbst, nie über Portale, die sie nur weiterreichen.
2. Nimm nur, was neu und konkret ist: eine Zahl, ein Termin, eine Entscheidung, ein neues Produkt. Kein Ratgeber, keine Listicles, keine Pressemitteilung ohne Inhalt.
3. 4 bis 6 Meldungen. Erst eine pro Thema, dann eine zweite zu den Themen mit den meisten Meetings. Findest du zu einem Thema nichts Neues und Konkretes, lass es weg, statt etwas Schwaches zu nehmen.
4. Titel: dein eigener, sachlicher deutscher Titel, höchstens 70 Zeichen, mit dem wichtigsten Fakt darin.
5. TLDR: genau 3 Zeilen, Deutsch, je höchstens 90 Zeichen.
   - Zeile 1: was passiert ist, mit wer, was und der wichtigsten Zahl. Sie nennt das Ding beim Namen und ist auch ohne Titel verständlich (kein „es“, „das“).
   - Zeile 2: das Detail, das man wissen muss (wie, ab wann, für wen, Preis).
   - Zeile 3: was daraus folgt oder was noch offen ist, so wie es im Artikel steht.
   Nur Fakten aus dem Artikel. Nichts dazuerfinden, nichts aus deinem Wissen ergänzen. Wiederhole nicht den Titel. Keine Füllwörter wie „wichtig“, „spannend“, „zeigt“, „unterstreicht“.
6. Lesezeit: geschätzt aus der Länge des Artikels (200 Wörter pro Minute).
7. Antworte nur mit JSON: [{"thema", "titel", "quelle", "url", "datum", "lesezeit_min", "tldr": [3 Zeilen]}]
```

## 7 Dec 2026: prompt v3 and v4 (after Robin's tech-news-agent)

**Task** (Robin): the v2 items were "Sau uninteressant … Who cares?"; his
own tech-news agent (private repo, a weekly sweep posted to Slack) gave much
better items. Find out why and iterate the prompt until the results are
good. Cards: no generated cover art, text only.

**Why the earlier agent was better** (its instructions, read 7 Dec):

1. A compass of standing research questions in the person's own words,
   not topic nouns. Topic nouns from meetings ("what we talked about")
   pull general news; questions ("what I want to find out") pull things
   one can act on.
2. A lens on the stack and the product, so every item gets a "fit" line.
3. A curated list of primary sources and voices, plus Reddit and HN for
   practitioners; aggregators only as an entry point.
4. No time window: a weekly sweep, "new to me" via a seen-list instead of
   "from the last 7 days".
5. Learned preferences from thumbs up/down, as an editable file with
   exemplars.
6. Every item opened at the primary source, date and key number checked.

**v3** adds a profile step: from the week's meeting summaries, Sonnet
writes role, stack, 6–10 open questions in first person, themes and
sources (no people, customers or internal project names). The news prompt
searches by those questions, has no time window, keeps only concrete
events, asks per item "would I build, test or decide differently this
week?", and writes a one-line "für dich". Result: 10 items, all on the
person's actual work (agent harness papers, API changelogs, platform
pricing, a court ruling on consent records). A second run with the
person's learned preferences from the old agent changed 3 of 10 items
towards the liked kinds. Check of 14 TLDR lines: 9 supported, 3 partly,
2 not in the source (a price comparison and an API claim added from the
model's own knowledge).

**v4** adds: every number, comparison and limit must be in the article;
abstract-only reads say so; before answering, reopen each article and
strike what isn't there. Result: 9 items; check of 14 lines: 12
supported, 2 only partly checkable (the checker couldn't read that part),
0 wrong. The agent marked one item "Nur Abstract gelesen" itself.

Also learned: a headless `claude -p` run picks up the user's global
instructions and appends prose after the JSON; the plugin must run with
its own settings and an output schema. Each run takes 2.5–4 minutes.

### Prompt (profile, v3)

```
Unten stehen die Zusammenfassungen meiner Meetings der letzten 7 Tage. Daraus soll ein News-Agent lernen, was er für mich suchen soll.

Schreib ein kurzes Profil, nur aus dem, was in den Meetings steht:
- rolle: ein Satz, was ich beruflich mache und baue.
- stack: Werkzeuge, Modelle, Plattformen, APIs, die ich nutze oder baue (öffentliche Namen).
- fragen: 6 bis 10 offene Fragen, auf die ich gerade Antworten suche, in der Ich-Form, so konkret wie in den Meetings („Wie kalibriere ich …“, „Lohnt sich X statt Y für …“). Nur Fragen, die die Außenwelt beantworten kann (Releases, Paper, Erfahrungen anderer), keine internen.
- themen: 4 bis 6 Themenfelder, zu denen ich Neues sehen will.
- quellen: 8 bis 15 Primärquellen und Stimmen, wo es Neues zu diesen Themen zuerst gibt (Hersteller-Blogs, Changelogs, Fachleute, Subreddits), als Domain oder Name.

Nie Namen von Personen aus den Meetings, Kunden, Kollegen oder internen Projektnamen. Antworte nur mit JSON: {"rolle", "stack": [], "fragen": [], "themen": [], "quellen": []}
```

### Prompt (news, v4)

```
Du bist mein News-Agent. Einmal pro Woche suchst du, was ich von dieser Woche wissen sollte, für meine Arbeit.

Mein Profil (aus meinen Meetings):
{PROFIL}

Was ich bisher bewertet habe (Gelerntes):
{GELERNT}

Schon gezeigt (nicht wiederholen): {GESEHEN}

## Suchen
- Kompass sind meine Fragen. Bevorzuge, was eine davon beantwortet oder voranbringt. Danach zählt der Stack.
- Pro Thema mehrere Suchen (release, update, announcement, paper, changelog). Fang bei meinen Quellen an. Folge Links bis zur Primärquelle (Hersteller-Blog, Changelog, Paper, Doku) und berichte von dort.
- Such auch bei Praktikern: Reddit, Hacker News, Blogs von Fachleuten. Folge einer Spur, wenn sie interessanter ist als die geplante Suche.
- Kein festes Zeitfenster: Maßstab ist neu für mich und noch gültig. Bei Älterem prüfen, ob es nicht abgekündigt oder überholt ist.

## Aufnehmen
- Nur ein konkretes Ereignis: Release, Update, Paper mit Ergebnis, Regeländerung, belastbarer Erfahrungsbericht mit Zahlen.
- Nicht: Listicles, Meinung ohne Daten, allgemeine Wirtschafts- oder Verbrauchernachrichten, die mein Stack nicht berührt.
- Test pro Meldung: Würde ich deswegen diese Woche etwas anders bauen, testen oder entscheiden? Wenn nein, raus.
- Jede Meldung an der Primärquelle öffnen: Datum holen, Kernzahl prüfen. Nicht prüfbar: raus.
- 6 bis 10 Meldungen. Lieber weniger als schwache.

## Schreiben (Deutsch, Originaltitel bleibt)
- titel: Originaltitel der Primärquelle.
- tldr: 3 Zeilen, je höchstens 100 Zeichen. Zeile 1: was es ist und was neu ist, mit Namen. Zeile 2: die Substanz (Zahl, Benchmark, Versionsunterschied, Preis). Zeile 3: Grenze, Haken oder was offen ist.
- Jede Zahl, jeder Vergleich („doppelt so teuer wie …“) und jede Einschränkung muss so im Artikel stehen. Nichts aus deinem Wissen, nichts aus anderen Quellen dazurechnen. Hast du nur den Abstract gelesen, schreib nur, was im Abstract steht.
- Prüfen vor der Antwort: Öffne jeden Artikel noch einmal und geh jede TLDR-Zeile durch. Was nicht wörtlich oder sinngemäß drinsteht, streichst oder korrigierst du.
- fuer_dich: ein Satz, welche meiner Fragen oder welchen Teil meines Stacks es betrifft und was ich damit tun könnte. Kein Zitat, keine Floskel.
- Antworte nur mit JSON: [{"thema", "titel", "quelle", "url", "datum", "lesezeit_min", "tldr": [3], "fuer_dich", "frage_nr"}]
```

## 8 Dec 2026: the default from meetings alone, for business users too

**Task** (Robin): the questions must come from the meetings alone, and the
default that comes out must be high quality, "sonst ist das Produkt kacke",
for business users too. Everything must stay editable through Sokki's CLI,
so Claude, ChatGPT and other agents can change it.

**Where the 10 questions came from** (the v3/v4 run of 7 Dec): only the
meetings. The profile prompt saw the summaries of the 20 meetings of the
last 7 days (`sokki meetings --since 7d`, `sokki get ID --max-tokens 1500`)
and nothing else. The old agent's preference file went into one comparison
run (v3b) only; v4 ran with "Gelerntes" empty. From the old agent came the
*method* (questions as compass, sources, no time window, fact check), not
content.

**Test set:** `news-personas-made-up` (docs/evals.md): 8 made-up work weeks
of business people, 16–17 meetings each: sales lead in machinery, tax
adviser, home-care HR lead, natural-cosmetics web shop, freight-forwarding
ops (English), heating/plumbing trade, and two hard ones with several roles
and client industries that aren't their own. Each week has 8 hidden
reference questions. Plus the maintainer's real week (private, numbers
only).

**Scoring:** a blind Opus judge per profile (each question: grounded,
answerable from outside, concrete 1–5, worth 1–5; reference questions
covered; leaked names). Per news page: an Opus judge in the person's shoes
(relevance 1–5, "would act on it" 0/1, TLDR, "für dich", 1–10 overall), a
Sonnet check of every TLDR line against its URL, and a blind pairwise
judge (page A vs B, both orders).

**Profile (questions from meetings):**

| Prompt | Business weeks: reference questions covered | Concrete | Worth | Real week: concrete / worth |
|---|---|---|---|---|
| v3 (7 Dec) | 7–8 of 8 (8 weeks) | 4.1–4.8 | 4.1–4.6 | 3.2 / 3.6 |
| v5 (business wording, steps) | 6–8 of 8 | 4.2–4.8 | 4.1–4.5 | 4.0 / 3.4 |
| v6 (+ name of "me", several roles) | 7–8 of 8 (4 weeks) | 4.5–4.8 | 4.1–4.4 | 3.7 / 3.5 |
| v7 (v3 rewritten + privacy) | 7–8 of 8 | 4.1–4.7 | 4.0–4.7 | 3.4 / 3.6 |
| v8 (v3 + privacy + cites) | 7–8 of 8 | 4.2–4.7 | 4.0–4.4 | 3.5 / 3.5 |

Every profile was grounded (no invented question) and answerable from
outside. Business weeks are easy for every version; the real week is the
hard one (several roles, people presenting their own work, terse
summaries). Found and fixed: v6 put an internal revenue range into a
question, v7 put the own company, own products and a supplier into the
tool list. Questions go to a search engine, so v8 forbids names of people,
customers, suppliers, the own company and products, and internal numbers.

**News pages** (one run each; the judge's absolute scores saturate around
8/10, so the pairwise judge decides):

| Pipeline | Business weeks: relevance / would act | Lines checked, wrong | Real week: relevance / would act |
|---|---|---|---|
| v3 profile + v4 news (7 Dec) | 4.48 / 0.85 (6 weeks) | 165, 2 wrong | 4.4 / 0.8 |
| v5 + v5 | 4.56 / 0.83 | 147, 1 wrong | 4.2 / 0.5 |
| v6 + v6 | 4.43 / 0.73 (3 weeks) | 90, 0 wrong | 3.7 / 0.6 |
| v7 + v7 | 4.41 / 0.69 | 165, 0 wrong | 4.0 / 0.6 and 3.8 / 0.7 (two runs) |

Pairwise v3/v4 vs v7, two orders each: v3/v4 wins machinery (clearly),
home care (clearly), web shop and the real week; v7 wins tax adviser,
freight and trade (narrowly). The two orders always agreed, so the judge is
stable, and the differences come from which articles a run finds, not from
the wording. Business wording did not help: the 7 Dec prompt, written with
tech words ("Stack", "Changelog"), already finds Landesamt values, BAG
rulings, KfW programmes and BMF letters for the business weeks.

Examples of what the default finds for business weeks (made-up people, real
sources): the 2027 regional wage levels for care in Hesse; a Federal Labour
Court ruling on repaying recruitment fees; BAMF job-language courses; the
draft cut of heat-pump subsidies for non-EU devices; the UBA FAQ on F-gas
split units; Amazon FBA fee changes for beauty; the end of "climate
neutral" claims based on offsets since 27 Sep 2026.

Most common miss (judge reasons): an open question gets no item at all, or
only a page from 2022. v8 adds a coverage pass: before writing, go through
the questions, and search again for each one without an item.

### Editable by agents: the News plugin on the CLI (proposal, not built)

Robin (8 Dec): everything must stay editable through Claude, ChatGPT and
other agents, via Sokki's CLI. Same pattern as `sokki coach profile` and
`sokki prompt` (CLI.md): the app and the CLI change the same files, and
Sokki notes who changed what ("zuletzt geändert von Claude").

```bash
sokki news [--json]                       # this week's items
sokki news run [--json]                   # search now
sokki news profile [--json]               # role, tools, questions, themes, sources; each with who set it
sokki news profile --again                # new from the last 7 days of meetings
sokki news profile --set < profile.json   # replace it (an agent writes it)
sokki news question add "…" [--pin]       # pinned: stays when Sokki rewrites the profile
sokki news question remove N | pin N | edit N "…"
sokki news source add DOMAIN | block DOMAIN | remove DOMAIN
sokki news feedback ITEM up|down [--reason topic|source|known|tldr|"text"]
sokki news learned [--json]               # what News learned from feedback; --set to edit
sokki prompt get|set|reset news-profile   # the two prompts, like every other prompt
sokki prompt get|set|reset news
```

- Every week Sokki rewrites only its own questions. Questions the person
  or their agent added or pinned stay. A question they removed stays out.
- Each question keeps its "aus" cites, so the page "Deine Fragen" can say
  which meetings it came from.
- The MCP server only reads (CLI.md). Claude Code and Codex write through
  the CLI. Claude Desktop, which has no shell, writes in the app, unless
  the MCP server later gets a write tool for News.

**v8** (v3 profile + privacy rule + cites; v4 news + coverage pass +
"für dich" at most 140 characters): business weeks 4.33 / 0.73 (relevance /
would act, 6 weeks), the two hard weeks 4.3 and 4.4; 177 lines checked, 0
wrong, 3 partly. Real week 3.8 / 0.5. Pairwise v3/v4 vs v8, two orders
each: v8 wins machinery, web shop, freight (clearly); v3/v4 wins tax adviser
(clearly), home care, trade and the real week. Again a tie on business
weeks.

**Result:** from meetings alone, the default finds the right questions for
business people (7–8 of 8 reference questions, none invented, no names
since v8), and their pages hold what they'd act on: about 4.4 of 5 for
relevance, 0–2 wrong lines in about 170 checked per round. Rewording the
prompt no longer moves quality; which articles a run happens to find does.
v8 becomes the default because it is as good and keeps names and internal
numbers away from the search engine. The maintainer's own week (several
roles at once) stays the hardest case, and the v4 page of 7 Dec still wins
there.

**Next levers** (not prompt wording): search per question (one search agent
per question, then pick the best 8–10, so no question goes empty); the
person's thumbs as preferences (v3b moved 3 of 10 items); a seen-list across
weeks; and the person's own ratings as the real test, because the judge's
scores saturate around 8/10.

Runs: `$SOKKI_EVALS/runs/news/` (profile/<ver>/, items/<news>-<profile>/),
prompts in `$SOKKI_EVALS/news-personas-made-up/tools/prompts/`.

## 8 Dec 2026 (later): the plain path on Robin's own week

Task (Robin): "Claude just gets my meetings via the CLI: how good are the
questions, how good are the articles? Two runs on the articles, to see how
much quality varies."

Setup: one `claude -p --model sonnet --allowedTools "Bash(sokki:*)"` call
with the v8 profile prompt, changed only so that Claude reads the meetings
itself (`sokki meetings --since 7d`, `sokki get`, `sokki search`) instead
of getting pre-built summaries. Then the v8 news prompt twice (Sonnet,
WebSearch + WebFetch), each judged by Opus in Robin's role and checked
line by line against the source (Sonnet + WebFetch). Robin's week:
22 meetings, 1–7 Dec, private; no question or article text here.

| | profile | news run 1 | news run 2 |
|---|---|---|---|
| time | 1.4 min | 6.4 min | 12.3 min |
| output | 10 questions, all with cites | 10 items | 10 items |
| judge | belegt 9/10*, wert Ø 3.4, konkret Ø 3.7, sources 4/5, no names | note 7/10, relevant Ø 3.5, would act 3/10 | note 7/10, relevant Ø 3.7, would act 4/10 |
| TLDR check | | 27/30 lines confirmed, 1 wrong, 2 partly (one page mostly images) | 30/30 confirmed |

*The judge's meeting text lacked two meetings from 1 Dec that Claude had
read, so its one "not belegt" question is a judge-input gap, not an
invented question.

Variance: 2 of 10 articles identical in both runs, 3 more on the same topic
from a different page, 5 different. The two best items (relevance 5) cover
the same question in both runs. Each run had one stale or old item (a
signup deadline already past; a 2022 guidance PDF).

Compared with the pre-built input (v8, real week: relevance 3.8, would act
0.5), the plain CLI path is about as good (3.5/3.7, 0.3/0.4): giving
Claude the CLI instead of summaries costs no quality and takes 1.4 min.
Both judges name the same gaps: Robin's job change (left out on purpose,
Robin decides) and funding of small AI start-ups.

## 8 Dec 2026: News page layout, readable instead of cards

Task (Robin, on four card designs): "ugly and unreadable … cards are not a
must; look around the internet for inspiration."

Why the cards failed: 13 px grey text on dark grey, two or three columns,
topic colours, chips and four buttons on every item.

Looked at (8 Dec): the TLDR AI newsletter page (one column ~576 px, ~17 px
text, bold linked headline, one prose paragraph, section headings),
Techmeme (headline first, source small above, one sentence after a dash),
Particle (image cards; see the correction below), Axios Smart
Brevity (bold lead-ins such as "Why it matters"), Semafor (facts apart
from analysis). Readability guidance: 50–75 characters per line,
generous line height.

New versions (canvas boards News-Lesen-A…D): A newsletter column with
section headings (recommended), B bold lead-ins per line, C list plus
reading pane, D "the most important in 30 seconds" plus a list. All use
16–17 px text, light text colour, at most ~75 characters per line, no
topic colours, quiet thumbs next to the source, the headline as the link.

Sources: https://tldr.tech/ai/2026-12-07, https://www.techmeme.com,
https://particle.news, https://www.axioshq.com/smart-brevity,
https://www.semafor.com/article/10/18/2022/what-is-a-semaform-anyway-and-why-should-you-care,
https://doc.wikimedia.org/codex/main/style-guide/typography.html

## 8 Dec 2026 (evening): images that belong to the item, 8 layouts

Correction (Robin): "I don't want bad image cards, not no image cards."
What he rejected were generic pictures with nothing to do with the
article. Particle's look with real article images is fine.

Rule used: an item gets an image only when the image comes from the item
itself, in this order: the article's og:image if it is not just a logo, a
figure from the paper (arXiv PDFs: `pdfimages`, or a `pdftoppm` crop for
vector figures), the cover of the document, a screenshot from the docs
page. In Robin's week 6 of 10 items had one. The other 4 get a "Die Zahl"
tile: one key figure quoted verbatim from the source. For production that
needs a new prompt field `zahl` (at most 50 characters, verbatim, checked
like the TLDR lines). Never stock pictures, never the source's name or
logo as a placeholder.

Eight layouts on the canvas (News-Bild-1…8), with my own rating out of 10:

| # | Layout | Rating | Main weakness |
|---|---|---|---|
| 1 | Particle grid: lead item wide, then 3 columns | 8 (recommended) | items without an image look thinner |
| 2 | Magazine: large lead, two columns below | 7.5 | long page before the later items |
| 5 | Masonry (3 columns, natural heights) | 7.5 | reading order zig-zags |
| 4 | Lead item plus list, thumbnails on the right | 7 | thumbnails too small for paper figures |
| 7 | List plus reading pane | 7 | only one item readable at a time |
| 3 | Newsletter column with images | 6.5 | images interrupt the reading flow |
| 8 | Story feed, one item per screen | 6 | lots of scrolling for 10 items |
| 6 | Rows per topic (sideways scroll) | 5.5 | hides items behind sideways scrolling |

Source: https://particle.news (looked at 8 Dec).


## 8 Dec 2026 (night): Robin picks the Particle grid; executive summary instead of TLDR

Robin picked layout 1. What was missing: "a really useful TLDR I can act on.
It's out of context, it should be a real, very short summary, more of an
executive summary."

Change: two new item fields, written by Sonnet from the source (WebFetch)
in a second pass after the news run:
- `schlagzeile`: German, at most 70 characters, says what holds (instead of
  the paper's or the authority's title).
- `kurz`: 2–3 sentences, at most 280 characters. Sentence 1 answers the
  user's question, answer first ("in principle yes", "partly", "not
  answered", "open"); sentence 2 the key evidence (number, rule, result);
  a third only for a real catch or a next step.
The card also shows the question the item answers (short label), since the
old TLDR lines lacked exactly that context.

Check: a separate Sonnet run verified every sentence against the source:
36 of 40 supported, 3 partly, 1 wrong. The wrong one was a claim of
absence ("the page doesn't give the licence"), which is the weak spot of
this format: "the source doesn't say X" sentences need the same check as
facts. After fixing from the verifier's notes, a second check found the
four items fully supported except one headline bound (fixed).

Prompt: `real-cli/exec/prompt.md` in the private run folder; numbers only
here, no item text.

## 8 Dec 2026 (late): news summaries, 7 formats × 2 models on Robin's 10 items

Task (Robin): the summary is still hard to grasp; "no hooks, this is not a
news portal paid per click. Summaries that let me find out as fast as
possible whether it's worth reading; ideally I don't need to read the
original at all. And immediately shareable, straight into Slack." Which
model writes it? Is it the local one?

Answer: Claude Sonnet 5.5 through the user's own Claude sign-in
(`claude -p`), not the local model. Model ids confirmed from the CLI's
`modelUsage`. News needs web search anyway, so it already depends on that
sign-in.

Why the old version was bad (three causes):
1. The writer only saw WebFetch digests of each page (the tool hands the
   page to a small model first), never the full text.
2. The prompt said "answer my question first", which produced leads such
   as "partly:" or "not answered:" that refer to a question the reader of
   a shared post never saw.
3. A 280-character limit squeezed numbers out of their context. The
   "key figure" tile had the same problem.

Setup: full source texts (PDF via `pdftotext`, JS pages via headless
Playwright, capped at 60k characters each), 10 items, formats A–G, each on
Sonnet 5.5 and Opus 5.5. Opus 5.5 rated every version blind in Robin's
role (role and his words in the prompt), two runs with different shuffles,
1–5 on clear / can decide / replaces reading / shareable / factual /
fast, plus 1–10 overall. A separate Sonnet run checked every statement of
the top versions against the source text.

| Format | Model | Overall (1–10) | Fast (1–5) | Shareable (1–5) | Best in | Statements supported |
|---|---|---|---|---|---|---|
| G: claim title, 3–4 points (who says it and how reliable; hard numbers; catch), "read the original if …", private line ≤160 chars | Sonnet | 7.95 | 4.50 | 4.90 | 8 of 20 | 87/92, 0 wrong |
| D: 3–5 takeaways + "read the original if …" | Sonnet | 7.85–7.95 | 3.10–3.75 | 4.35–4.70 | 5 of 40 | – |
| D | Opus | 7.75–7.90 | 2.95–3.10 | 3.95–4.35 | 6 of 40 | 102/111, 0 wrong |
| G | Opus | 7.45 | 4.05 | 4.55 | 5 of 20 | 78/92, 2 wrong |
| E: 3 points + "read the original if …" | Opus / Sonnet | 7.45–7.55 / 7.25 | 4.35–4.95 / 4.55 | 4.80–4.85 / 4.95 | – | 84/88 / 78/80, 0 wrong |
| B: one paragraph | Sonnet / Opus | 7.35 / 7.15 | 4.00 / 3.90 | 4.85 / 4.45 | – | 81/85 (Sonnet) |
| A: 3 points, no reading verdict | Opus / Sonnet | 7.25 / 6.80 | 4.40 / 4.50 | 4.45 / 4.65 | – | 85/97, 1 wrong (Opus) |
| C: What / Why it matters / Numbers / But | Sonnet / Opus | 6.10 / 6.00 | 2.50 / 1.70 | 3.55 / 3.15 | – | – |
| Old (answer-first, ≤280 chars, WebFetch) | Sonnet | 3.50–4.30 | 5.00 | 1.45–2.10 | 0 | – |

Round 1 judged A–E plus the old version; round 2 judged G, F, D, E-Opus
and the old version. Ranges cover both rounds.

Findings:
- Sonnet is enough, and here more accurate than Opus. Opus drew more of
  its own conclusions, which is where its wrong statements came from.
- The judge's wish list across all four runs: a claim as the title; the
  source type and date in a fixed place (preprint, vendor claim,
  authority, docs); a flag when a source is old (an authority guideline
  from 2022 is not news); the link in the shared text; the private line
  as one actionable sentence.
- Recurring imprecision in every format: a number that holds only for a
  subset (one model, one task group) stated as if general. The prompt now
  asks for the scope, but it still happens in about 1 statement per 20.
- Without a length cap, the private line grew to 400–600 characters of
  advice, and that is where most of F/Opus's 5 wrong statements were. G caps it at 160.

Design (canvas boards News-Sum-1…4, News-Slack): the card shows the claim
title, point 1 as a grey sub-line, the other points, "read the original
if …", and the private "for you" line. Source type and date sit in the
footer; a year older than the current one shows in amber. A Slack button
on each card posts title, points, reading line and link as the user into
a chosen channel, after connecting Slack once (Sokki does the step
itself). The "for you" line is never shared. Images come only from the
content (5 of 10); the key-figure tile is gone.

Prompt: `$SOKKI_EVALS/news-personas-made-up/tools/prompts/news-summary-g.md`.
Run outputs stay private (Robin's week).

## 9 Dec 2026: News from your own questions, News as the first plugin

**Task** (Robin): building the News agent into Sokki makes no sense yet.
Better: define general topics or questions, and a system in which the
agent keeps itself up to date. Questions from meetings "could be cool very
rarely", but they would need managing and as a feature they are
"unexpected, a bit random". If News comes, it comes as a plugin: "maybe
that's the thing: we allow creating plugins after all, and this is the
first plugin we offer, to show the concept. And people can create their
own." For News itself: extract the questions and keep thumbs up/down, both
as data; the questions editable somewhere on the News page. Show all
plugin designs again, iterate plugins and News together.

**Direction (open, Robin picks the designs)**

- News questions come from the person, not from meetings. Sokki can turn
  one sentence into questions (see the test below), and the person edits
  them. A one-off "suggest from my meetings" stays possible later, never
  as the default.
- This also settles a conflict with the rule of 3 Dec ("whatever reaches
  the network reads none of the user's data"): the 8 Dec pipeline read
  meetings and searched the web in one Claude session. With own
  questions, the News job reads only its questions and thumbs, and sends
  only the questions to the web search.
- Plugins can be made by anyone. News is the first, "von Sokki", and the
  template for the most common kind: an agent with its own page that
  follows questions, gets thumbs and learns. The rules from 3 Dec still
  hold: shared plugins are public, names and companies become
  placeholders first, network and data stay apart.

**Data (proposal).** A plugin is a folder; the app and the CLI change the
same files, and the app shows who changed what last.

```
plugins/news/
  plugin.toml      name, schedule, what it reads, what it sends, needs a Claude sign-in
  prompt.md        search and summary (format G, 8 Dec)
  fragen.json      [{"id", "text", "label", "von": "du"|"news", "status": "an"|"selten"|"pause"|"vorschlag"}]
  feedback.jsonl   {"ts", "meldung", "frage", "url", "daumen": "hoch"|"runter", "grund"?}
  gelernt.md       what News concludes from the thumbs; rewritten after each run, editable
  gesehen.jsonl    links already shown
  ausgaben/        one file per run
```

News never changes a question by itself. From the thumbs it proposes:
"2× thumbs down on this question: only report when rules or prices
change?", "2 benchmark items thumbed up: add a question on agent
benchmarks?". The person says yes or no. CLI additions to the 8 Dec
proposal: `sokki plugin new NAME --from news`, `sokki plugin share NAME`
(shows which names get replaced first).

**Test: a plugin from one sentence** (Sonnet 5.5 through the Claude
sign-in, made-up request "Förderprogramme und Zuschüsse für mein kleines
Software-Startup in Deutschland"):

- Questions: 15 s, 5 questions with chip labels, sources and a schedule.
  2 of 5 overlap ("new programmes" and "federal, state and EU
  programmes"), so the drafts show 4. Next prompt round: ask for 3–4
  questions that don't overlap.
- Trial run with WebSearch and WebFetch: 1.6 min, 2 items (3 were asked
  for). Both sources exist and are current (KfW press release of
  27 Oct 2026, EIC news of 5 Nov 2026), checked against the page text.
  1 of 2 titles mixed two numbers: "commitments up 34 % to €225m", while
  the page says the number of commitments rose 34 % and the volume 75 %
  to €225m. The same subset error as in the 8 Dec summaries.

**Designs** (canvas "Sokki Plugins Entwürfe", page "Neu 9.12."; the canvas
now has pages: Neu 9.12., Plugins bisher, News bisher, Produkte):

| Board | What | My rating |
|---|---|---|
| P1 | Plugins page: News installed, one sentence → Claude builds questions, sources and a trial run in a side panel → install; sharing checked by default | 8 (recommended) |
| P3 | Browse library: News as the first plugin on top, community below (examples made up) | 7 |
| P2 | "Use News as a template": a form with own questions, no AI while creating | 6.5 |
| P4 | Plugin as a folder: files, `fragen.json`, terminal commands for Claude and Codex | 6 |
| N1 | News grid as on 8 Dec; questions as chips (also filters); "Fragen bearbeiten" opens the list with status, edit, add, suggestions | 8 (recommended) |
| N4 | Panel "Wonach News sucht": questions, suggestions, what it learned, files | 7.5 |
| N3 | Grouped by question, ordered by thumbs; an empty question shows "nothing new" | 7 |
| N2 | Questions as a column on the left, cards in two columns | 6.5 |

The 8 questions on the News boards are the 8 Dec meeting questions made
general; the items are the real ones of 8 Dec; the thumbs are simulated.
P4 and N4 are the layer for agents (same files, CLI), not a replacement
for P1/N1.

Prompts: `$SOKKI_EVALS/news-personas-made-up/tools/prompts/plugin-extract.md`,
`plugin-probe.md`. Runs: `$SOKKI_EVALS/runs/news/plugin-builder-2026-12-09/`.

**Sources**

- KfW, ERP-Gründerkredit StartGeld, 27 Oct 2026: https://www.kfw.de/%C3%9Cber-die-KfW/Newsroom/Aktuelles/Pressemitteilungen-Details_911168.html
- European Innovation Council, €1.8 billion for 2027, 5 Nov 2026: https://eic.ec.europa.eu/news/european-innovation-council-launches-eur18-billion-funding-2027-2026-11-05_en
- Network and data apart, public by default: `docs/research/skills-2026-12.md` (3 Dec 2026)

## 9 Dec 2026 (later): plugins for notes and meetings, not web bots

**Task** (Robin): the plugin examples (funding radar, tenders, competitors)
are classic web bots that have nothing to do with dictations or meetings.
Which plugin ideas work on notes and meeting notes? A company brain that
prepares the data? Which Obsidian plugins are the most important and most
downloaded?

**Obsidian, by downloads** (`community-plugin-stats.json` in
obsidianmd/obsidian-releases, state 9 Dec 2026: 11,448 community plugins,
171.4 M downloads in total):

| # | Plugin | Downloads | What it does |
|---|---|---|---|
| 1 | Excalidraw | 9.31 M | drawings in notes |
| 2 | Templater | 6.37 M | dynamic note templates |
| 3 | Dataview | 5.47 M | queries over all notes, as tables and lists |
| 4 | Tasks | 4.75 M | tasks across the vault, due dates |
| 5 | Copilot | 4.35 M | AI agents (Claude Code, Codex …) inside the vault |
| 6 | Git | 3.59 M | version control and backup |
| 7 | Advanced Tables | 3.44 M | table editing |
| 8 | Calendar | 3.34 M | daily notes by date |
| 9 | TaskNotes | 2.96 M | one note per task, calendar |
| 10 | Claudian | 2.94 M | Claude Code / Codex inside the vault |
| 12 | Kanban | 2.88 M | boards from Markdown |
| 14 | QuickAdd | 2.42 M | quick capture into notes |
| 17 | Omnisearch | 2.21 M | search incl. PDFs and OCR |
| 18 | Importer | 1.98 M | import from Apple Notes, OneNote, Notion … |
| 23 | Smart Connections | 1.29 M | related notes while writing (AI) |
| 34 | Local REST API with MCP | 0.90 M | outside tools read and write notes |
| 37 | Periodic Notes | 0.82 M | daily, weekly, monthly notes |

What this says:
- The top is not content that comes in from outside. It is structure over
  the person's own notes: templates, queries, tasks, daily notes, search.
- AI agents working on the notes folder are now near the top: Copilot,
  Claudian and Smart Connections together have 8.6 M downloads.
- Meeting and voice plugins are small: all 318 plugins whose name or
  description mentions meeting, transcript, Whisper, voice, dictation,
  speech, recording, Granola, Fireflies or Otter add up to 1.0 M downloads,
  0.6 % of the total. The largest are a podcast sync (85k) and Whisper
  (61k); the 7 plugins that mention Granola together have 43k. In
  Obsidian, meeting data mostly arrives by sync from a meeting tool.

**Meeting and note tools** (desk research 9 Dec 2026; no vendor publishes
usage numbers, the only popularity signals are labels and order):

- Granola Recipes (saved prompts, Sep 2025; on one meeting or across
  folders, people and companies): "Coach me", "Prep me", "Write a brief",
  "Prep my day", "How I like to work"; an idea library of 41 cards
  (catch up on what I missed, weekly update, prep a 1:1, what blocked
  deals, themes across customer calls with quotes). Granola also has
  person and company pages that collect every note about someone.
- Fireflies AI Apps (200+, Apr 2025), labelled "Popular": BANT, Objection
  Handler, Board Meetings Summary, Goal Progress Tracker, Decision Maker
  Identifier, 1:1 Conversation. AskFred suggests: action items this week,
  prep for the next meeting, weekly digest.
- Fathom: 16 summary templates (sales formats, 1:1, kick-off, interview,
  retro). tl;dv: recurring reports across meetings (feature requests,
  objections, competitor mentions). Fellow, Notion, Jamie, Bluedot: note
  templates by meeting type.
- Zapier "popular integrations" for Fathom, Fireflies and Otter put Notion
  (or Airtable) first, then docs, task tools, Slack, CRM.
- Company brain: Granola person/company pages; Otter "knowledge engine";
  Read AI search with citations; Guru turns transcripts into cards a
  person verifies; Rowboat (open source, 205 points on HN, Feb 2026) keeps
  Markdown pages per person, project and topic, updated when a meeting
  changes them. What fails, by the people building it ("Ask HN: Are you
  building an AI company brain?", Nov 2026): keeping a wiki current, one
  source of truth, invented facts, and people not reading what is
  prepared.
- Yogurt (open-source Granola alternative, 308 points on HN, Nov 2026):
  the MCP link to Claude/ChatGPT keeps users with Granola; users move
  transcripts into Obsidian with a script; they want a different summary
  prompt per kind of recording.
- Surveys: 80 % want AI to summarise meetings and action items, 86 % to
  find information (Microsoft Work Trend Index 2023); about 25 % of time
  goes to searching for answers (Atlassian State of Teams 2025).

**Already in Sokki, so no plugin needed:** follow-up mail and Slack post
(Workflows), tasks handed to Claude Code (Workflows), "Coach me" (Coach),
the reminder before a meeting (Workflows), questions across all meetings
with cites (search, CLI, MCP).

**Plugin ideas on the person's own data** (a plugin = a page that keeps
itself current, plus steps; ranked by evidence and fit):

| # | Idea | What the page shows | Evidence |
|---|---|---|---|
| 1 | People and projects (company brain, stage 1) | one page per person, customer and project: last discussed, open, decided, each with its passage; updated after every meeting | Granola person/company pages and "Prep me"; Rowboat; `sokki people`, tasks, decisions exist |
| 2 | Open promises | every open item across meetings, closed when a later meeting says it's done; one click to Linear or Things | Obsidian Tasks 4.75 M, Kanban 2.88 M, TaskNotes 2.96 M; Work Trend Index 80 %; AskFred |
| 3 | Standing questions to your meetings | News for your own data: you set questions ("what do customers say about prices?"), the page updates after each meeting with passages and thumbs; nothing leaves the Mac | Dataview 5.47 M; tl;dv recurring reports; Granola recipes across folders |
| 4 | Templates by meeting type | 1:1, customer call, interview, retro, journal; picked by meeting type; the natural unit to share | Templater 6.37 M; Fathom 16, Granola 41; Yogurt users |
| 5 | Obsidian folder | each note as Markdown with [[person]] and [[project]] links, pages from #1 as files | 7 Granola sync plugins 43k in Obsidian; Yogurt users' scripts; Notion first on Zapier |
| 6 | Glossary → dictionary | names, terms and abbreviations from meetings and dictations; they also go into Sokki's dictionary so transcription gets them right | Sokki-specific; tl;dv's company-brain test wrote its glossary by hand |
| 7 | Day note | meetings, dictations and open items of one day | Calendar 3.34 M, Periodic Notes 0.82 M; Granola "Prep my day" |

The company-brain risk (stale, invented, unread) is smaller here: pages
are rebuilt from the transcripts after each meeting instead of kept by
hand, and every line carries its passage.

**Sources**

- Obsidian stats: https://github.com/obsidianmd/obsidian-releases/blob/master/community-plugin-stats.json, https://github.com/obsidianmd/obsidian-releases/blob/master/community-plugins.json
- Granola: https://docs.granola.ai/help-center/getting-more-from-your-notes/recipes.md, https://granola.ai/blog/say-hello-to-recipes, https://granola.ai/blog/granola-chat-just-got-smarter, https://docs.granola.ai/learning-hub/inspiration/gtm, https://docs.granola.ai/help-center/people-and-companies
- Fireflies: https://fireflies.ai/apps, https://guide.fireflies.ai/articles/1512776728-learn-about-global-askfred
- Fathom: https://help.fathom.video/en/articles/640768 · tl;dv: https://tldv.io/blog/tldv-recurring-ai-reports/, https://tldv.io/blog/company-brain/
- Zapier: https://zapier.com/apps/fathom/integrations, https://zapier.com/apps/fireflies/integrations, https://zapier.com/apps/otterai/integrations
- Company brain: https://news.ycombinator.com/item?id=46962641, https://news.ycombinator.com/item?id=50379710, https://www.getguru.com/blog/introducing-the-agentic-knowledge-base, https://otter.ai/blog/otter-ai-evolves-from-ai-notetaker-to-create-100b-enterprise-conversational-knowledge-engine-market
- Yogurt: https://news.ycombinator.com/item?id=50454625
- Surveys: https://www.microsoft.com/en-us/worklab/work-trend-index/will-ai-fix-work, https://www.atlassian.com/blog/state-of-teams-2025

## 9 Dec 2026 (night): maybe no plugins at all

**Task** (Robin): all the notes-and-meetings ideas feel unnecessary.
"Maybe we just don't need plugins. Why?"

**Decided: no plugins** (Robin, 9 Dec: "top"). Robin's three reasons of
30 Nov ("Idee: Persönlichkeit, Workflows & Community-Skills", round 4)
no longer hold:

1. "100k use cases, not everyone builds their own": the Workflows page
   now builds one from a sentence ("Neuer Workflow": Claude Code or Codex
   builds and tests it). No store is needed for the long tail.
2. "Earn money like app stores": too early. Open source makes items
   copyable, paying authors makes Sokki a platform operator (KYC, tax,
   liability), and GPT Store and Alexa Skills failed on supply without
   demand (stores research, 30 Nov).
3. "A platform is cool": a platform needs people who submit on their own;
   Sokki doesn't have them yet.

What a plugin adds over a workflow is only its own page and sharing. The
one real case for a page was News, and News with the person's own
questions no longer needs their meetings, so it isn't Sokki's job. People
extend their notes today by putting their own agent on them (Obsidian
Copilot and Claudian, 7.3 M downloads together), and Sokki already offers
that: CLI, MCP, the Claude skill, hooks, editable prompts. Every idea of
the earlier 9 Dec sections is either a feature to build in, if it
matters, or one sentence for "Neuer Workflow".

If decided: no Plugins block in the sidebar, no plugin library, no News
or Produkte inside Sokki. Coach, Workflows, CLI and MCP stay as they are.
The News findings (read full sources, format G) stay in this note for
anyone running News as their own agent.

The design specs for skills and plugins (`tests/skill-*-versions.spec.ts`,
`tests/skills-*.spec.ts`, `tests/skills-kit.ts`) were removed with this
decision; the drafts canvas "Sokki Plugins Entwürfe" is marked as dropped.
