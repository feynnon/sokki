# Demo video (30–45 s)

For the README and sokki.org. Made-up content only: no real meeting, name,
mail or account may appear in a frame. No sound needed (it autoplays muted),
no tracking: the file is served from sokki.org itself.

## Shots

| # | Time | What you see | Text on screen |
|---|---|---|---|
| 1 | 0–3 s | Black, the Sokki mark | Everything you say and type, on your Mac. |
| 2 | 3–14 s | TextEdit, empty page. Hold Right Option; the pill records; let go. The dictation lands formatted. | Speak anywhere. |
| 3 | 14–20 s | Chrome, a text field. Type `I'll definately send it today` and a space; `definately` turns into `definitely`. | Typos, fixed. |
| 4 | 20–36 s | Sokki, the sample meeting: speakers as circles, summary, decisions, tasks; one click on a cite jumps into the transcript. | Meeting notes. No bot. |
| 5 | 36–40 s | Black, the mark | Local, free, open source. sokki.org |

### What to say in shot 2 (made-up, read as written)

> Note for Anna, um, the launch moves to Monday. Two things: Ben sends the final
> copy by Friday, and I'll do the ad variants. No wait, two ad variants.

Sokki pastes it cleaned up, roughly:

> Note for Anna: the launch moves to Monday.
>
> - Ben sends the final copy by Friday.
> - I'll do two ad variants.

### Shot 4: the meeting

The sample meeting from setup (`Beispiel-Meeting`, made up: Anna, Ben, you,
"Launch plan for the spring campaign"). The list must show nothing else: record
it in a Sokki with an empty library (the test app, `SOKKI_TEST_*`), never in the
everyday Sokki, whose sidebar holds real meetings.

## Option A: screen recording (needs Robin, ~10 min, one take per shot)

Before: Do Not Disturb on, Dock hidden, desktop empty, Chrome in a guest
profile with no bookmarks bar, menu bar clock hidden, Display at 1440×900
(“More space” off). Record each shot with ⌘⇧5 → “Record Selected Portion”
around the window, then hand over the `.mov` files.

Cut: `scripts/demo/cut.sh shot1.mov shot2.mov … ` (titles, 1440 px wide, H.264
plus WebM plus poster).

## Option B: built from screenshots (no Robin time)

Remotion composition from the Playwright screenshots the tests already take
with made-up data (`docs/canvas-boards.json`: the sample meeting, the cites,
the pill, the word pill), with the typing and the pill animated on top. Fully
reproducible after every UI change; looks like a polished product film, not a
real take.

## Where it goes

- sokki.org: `website/demo.mp4` (+ `demo.webm`, `demo.jpg` poster) in the
  hero, `<video autoplay muted loop playsinline>`. Served by GitHub Pages, no
  third-party player, no tracking.
- README: GitHub renders a video only from a `user-attachments` URL. Upload
  the mp4 in the github.com editor (drag onto the README), put the URL in place
  of the hero `<p>`.
