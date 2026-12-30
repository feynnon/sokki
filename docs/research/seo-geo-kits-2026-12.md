# SEO and GEO kits, and where Sokki stands in search and AI answers (24 Dec 2026)

**Task (Robin, 24 Dec 2026):** the launch post of o11 Kits [1]: "could we
easily add this to Sokki, to keep improving SEO and GEO for Sokki? Would be
cool to list really high!" Read with `listing-seo-2026-12.md`.

## Short version

- **Yes, easy.** The "SEO & GEO" kit is a set of instructions for a coding
  agent (about 12,000 words), MIT, free [2][3]; only the search data costs
  money, per call. Nothing goes into the Sokki app.
- **Its weekly tracking is the useful part.** Built here as
  `scripts/ai-visibility.py`: one run costs about $0.04.
- **Its twice-weekly articles are not what Sokki lacks.** The pages are
  indexed and AI assistants describe Sokki correctly when asked. Nobody
  mentions Sokki elsewhere, so it never comes up unasked.

## Baseline, 24 Dec 2026

| Measure | Value | Source |
|---|---|---|
| ChatGPT names Sokki in buyer questions | 0 of 8 | script, US, English |
| Google AI Mode names Sokki in buyer questions | 0 of 8 | same |
| Both, asked about Sokki by name | 4 of 4 | same |
| Google clicks / impressions, 28 days | 4 / 256 | Search Console, 26 Nov–22 Dec |
| Average position | 14.7 | same; about half the impressions are the name "sokki" |
| Pages in Google's index | 22 (6 left out, 4 reasons) | Search Console |
| Impressions of `/vs/granola/`, `/vs/fathom/` | 5 each | Search Console |
| External links | 17, of which 10 LinkedIn | Search Console |

Hosts cited most in the 16 buyer answers: github.com 12, reddit.com 9,
youtube.com 6, then competitors' own sites and blogs at 5 or fewer. These are
the places that decide whether an assistant names an app. One run per question;
answers vary, so small changes from week to week mean little.

Already in place on sokki.org: robots.txt welcomes the AI crawlers, `llms.txt`
and `llms-full.txt`, sitemap, nine `/vs/` pages with FAQ schema.

## The kits

| Kit | Licence | What it does | For Sokki |
|---|---|---|---|
| o11 SEO & GEO 0.13.6 [2][3] | MIT | audit once, two new pieces and two refreshes a week, tracking every Monday | take tracking, the "cited pages" list and the link rules |
| AI Brand Check by WebGlazer, on o11 [4] | not checked | asks 4 assistants 12 questions, compares claims with the site; $0.17–0.41 a run | same idea, dearer; a deeper check once a quarter |
| claude-seo [5] | MIT, 36.8k stars | 30 sub-skills, technical audits | for a one-time technical audit |

Rules worth keeping from the o11 kit: ask the same questions word for word;
earn links, never buy or swap them; an honest page about where the competitor
is better; no page without checking what already ranks for it.

## What follows

1. **Mentions first**, in the places assistants cite: the YouTube video, an
   r/macapps post, GitHub stars and the open list entries.
2. **Measure weekly** with the script, next to the Search Console numbers.
3. **No article machine for now.** Many thin pages from a site with 17 links
   are unlikely to rank, and each one needs the owner's approval. A new page
   only when Search Console or the script shows a question worth answering.

Raw answers: `$SOKKI_EVALS/runs/ai-visibility/2026-12-24/`. Spent: $0.036.

## Sources (24 Dec 2026)

1. https://x.com/aryah_oztanir/status/2135437910543630604
2. https://o11.ai/kits/seo
3. https://github.com/o11-ai/o11-wallet-sdk (`src/ostack/content/playbooks/seo`)
4. https://o11.ai/kits/ai-brand-check
5. https://github.com/AgriciDaniel/claude-seo
