# Demo video (45 s)

On sokki.org (hero, `website/demo.*`, anchor `#demo`); the README shows a poster that links there. Made-up
content only: no real meeting, name, mail or account in any frame. Built
with Remotion in `video/` from screenshots of the fake app; Robin picked this
over a screen recording on 30.11.2026 ("I like Video B").

## Scenes (Robin's order, 30.11.2026)

| #   | Frames (30 fps) | Scene                                                                                                                         | Source                       |
| --- | --------------- | ----------------------------------------------------------------------------------------------------------------------------- | ---------------------------- |
| 0   | 0–75            | "Everything you say and type, on your Mac."                                                                                   | drawn                        |
| 1   | 75–330          | Dictation: spoken with "um" and a self-correction, pasted formatted with a list                                               | drawn (pill as in the app)   |
| 2   | 330–630         | Meeting notes: summary, a cite's quote, the jump into the transcript                                                          | `tests/demo-video.spec.ts`   |
| 3   | 630–900         | Autocorrect ("definately" → "definitely", "Backspace undoes a fix."), Vocabulary's "Learned from your writing" and "Heard as" | drawn + Vocabulary page      |
| 4   | 900–1110        | Your data, and a terminal: `sokki search`, `sokki tasks`, `hooks.toml`                                                        | Settings › Your data + drawn |
| 5   | 1110–1260       | Community skills, "Checked by Sokki", marked **Coming soon** (no skill store exists yet; Robin: keep it as coming soon)       | drawn, made-up skills        |
| 6   | 1260–1350       | "Local, free, open source." sokki.org                                                                                         | drawn                        |

The dictation pill (scene 1) is drawn to match the app's
(`src/overlay/RecordingOverlay.tsx`): accent dot, nine accent bars, the ✕, no
timer. On 1.12.2026 the video still showed a red dot with a timer, and the
word pill asking "Add Quorbit to Vocabulary?", which the app dropped in
0.2.81 (it learns quietly now); both were redrawn or removed.

## Music

"Slow Rain" by Alejandro Magaña (A. M.), Mixkit, Mixkit Stock Music Free
License (web videos and ads, no attribution). The licence allows it inside
the video, not as a file of its own, so the mp3 is not in the repo:
`curl -L -o slow-rain.mp3 https://assets.mixkit.co/music/122/122.mp3`.
How it was chosen: `docs/research/demo-video-music-2026-11.md`.

On sokki.org the video autoplays muted (browsers allow sound only after a
click); "Click for sound" sits in the middle for 4 s, then a speaker icon bottom right turns it on. With reduced motion it waits for a click.

## Rebuild after a UI change

Tried on 9.12.2026 and dropped: a re-render with the 0.2.138 interface and
an extra Search scene (50 s). Robin: "das alte video war besser, lass mal
das alte video drin". Ask before rebuilding it. Also: since the settings
sidebar (8.12.) the "your data" shot in `tests/demo-video.spec.ts` lands on
General; click "Data & Sharing" first.

```bash
# 1. Frames from the fake app (a free port: another checkout's dev server may hold 1420)
SHOT_DIR=$PWD/video/public/shots PW_PORT=1491 bunx playwright test tests/demo-video.spec.ts
# 2. Render
(cd video && npm i && npx remotion render SokkiDemo out/demo-master.mp4 --crf=16)
# 3. Music under it, files for the site
scripts/demo/cut.sh video/out/demo-master.mp4 -m slow-rain.mp3   # → website/demo.{mp4,webm,jpg}
```

Then the README poster (the title frame plus a "Watch the demo" button, linked
to sokki.org/#demo):

```bash
ffmpeg -ss 1.9 -i video/out/demo-master.mp4 -frames:v 1 -vf scale=1440:-2 /tmp/title.png
rsvg-convert -w 1440 docs/assets/demo-poster-button.svg -o /tmp/button.png
ffmpeg -i /tmp/title.png -i /tmp/button.png -filter_complex overlay -q:v 3 docs/assets/demo-poster.jpg
```

Why not a video in the README: GitHub plays only `user-attachments` uploads,
and an upload stays private (404 logged out) until it sits in saved GitHub
content. A tree-copied README and release notes edited via the API didn't
make it public (tested 1.12.2026).

Remotion is free for individuals and companies of up to 3 people
(remotion.dev/license).
