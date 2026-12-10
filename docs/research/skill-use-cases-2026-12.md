# Skills: the first ones, and a second default next to News (December 2026)

**Dropped 9 Dec 2026:** Sokki gets no skills or plugins (see `plugins-vs-workflows-naming-2026-12.md`). Kept as history.

## 6 Dec 2026: flow, cold start, second skill

**Task** (Robin, session "Idee: Persönlichkeit, Workflows & Community-Skills"):
library version C looks good, but there are no skills yet; he wants to see
which skills are on and switch them off. Propose one complete flow (find,
install, create, rights, where skills show) that follows "Don't make me
think". Find 3–4 use cases for a second skill next to News, which he wants
on by default.

### Result: the flow (design boards in the canvas "Sokki Skills Entwürfe")

- **Cold start:** the first skills are what Sokki already does: the steps
  on today's Workflows page, the coach pages ("Wer du bist", "Diese
  Woche"), the person's own hooks, and News. The community section starts
  empty and says so, with one button to share an own hook.
- **One page, search first** (version A of 4; its design spec was removed on 9 Dec):
  type what Sokki should do, below it what is on (switch per row), then
  what is off, then the community.
- **One card everywhere:** found, built or updated, a skill shows the same
  four lines (Wenn, Dann, Liest, Schickt an) and one button, Einschalten.
  It is the card Workflows' "Neuer Workflow" panel already shows.
- **Nothing found:** Enter is enough; Claude Code builds it in the side
  panel, tests it on a real meeting, and the card already says how it is
  shared (public, names and companies replaced; decided 3 Dec).
- **Rights:** no permission dialog up front. Only when an update wants to
  read more does the row turn amber, and the old version keeps running
  until the person says yes.
- **Where skills show:** only a skill with its own page (News) gets a
  sidebar entry, with a dot when new. All others report in one line under
  the meeting note ("✓ An alle gemailt · ✓ 3 Linear-Issues").
- Screens: a design spec with made-up data, removed on 9 Dec.

### Result: a second default skill (desk research, 6 Dec 2026)

| Candidate | What it does | Evidence | Day-1 value |
|---|---|---|---|
| **Offene Versprechen** (recommended) | Every commitment the person made, still open, with its passage; one click turns it into a Linear issue or reminder | Mem guide on open items; Granola post on tracking commitments | high: one meeting is enough |
| Vor dem Meeting | Before a calendar event: what was said with these people last time, what is open | Granola Briefs, Fellow meeting briefs, Notion meeting prep (crowded pattern) | low at first, needs calendar |
| Erfolgsliste | Running list of what the person shipped and decided, for reviews | brag-doc posts; Limitless users asking for wins | grows with history |
| Posts aus deinen Ideen | 2–3 drafts a week from the person's own dictations, never quoting others | Zapier/n8n templates, Tactiq | narrow audience |

Already covered elsewhere: Granola's "Coach me" recipe (strongest day-1
reaction on record) = the coach's "Wer du bist"; a weekly review = "Diese
Woche". Rule for all: count behaviour, never infer emotions of colleagues
(EU AI Act art. 5(1)(f) at work).

### Sources

- Granola Recipes / "Coach me": https://www.upstartsmedia.com/p/granola-launches-recipes
- Granola, commitments: https://www.granola.ai/blog/stakeholder-meetings-ai-notetakers-track-commitments-follow-ups
- Granola, pre-meeting briefs: https://www.granola.ai/blog/pre-meeting-brief-templates
- Granola, weekly briefing: https://www.granola.ai/blog/daily-weekly-briefing-from-meetings
- Mem, open items: https://get.mem.ai/guides/stop-losing-meeting-action-items
- Fellow meeting briefs: https://help.fellow.ai/en/articles/9773836-meeting-briefs
- Notion meeting prep agent: https://www.notion.com/custom-agent-templates/gaw-meeting-prep
- Read.ai meeting coach: https://www.read.ai/articles/ai-meeting-coach
- Brag doc with AI: https://tylersuzukinelson.kit.com/posts/i-forgot-to-keep-my-brag-doc-here-s-how-ai-saved-me
- Limitless round-up: https://feedback.limitless.ai/announcements/your-limitlessrewind-round-up-saved-voices-extended-context-and-shipment-updates
- Zapier content ideas from transcripts: https://zapier.com/blog/content-ideas-from-meeting-transcripts
- n8n transcript to LinkedIn: https://n8n.io/workflows/7020-transform-meeting-transcripts-into-linkedin-content-with-ai-and-google-docs/
- Tactiq repurposing calls: https://tactiq.io/learn/repurpose-call-transcripts
