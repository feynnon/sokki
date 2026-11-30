# Demo video (45 s)

On sokki.org (hero, `website/demo.*`) and at the top of the README. Made-up
content only: no real meeting, name, mail or account in any frame. Built
with Remotion in `video/` from screenshots of the fake app; Robin picked this
over a screen recording on 30.11.2026 ("I like Video B").

## Scenes (Robin's order, 30.11.2026)

| # | Frames (30 fps) | Scene | Source |
|---|---|---|---|
| 0 | 0–75 | "Everything you say and type, on your Mac." | drawn |
| 1 | 75–330 | Dictation: spoken with "um" and a self-correction, pasted formatted with a list | drawn (pill as in the app) |
| 2 | 330–630 | Meeting notes: summary, a cite's quote, the jump into the transcript | `tests/demo-video.spec.ts` |
| 3 | 630–900 | Autocorrect ("definately" → "definitely"), the word pill, Vocabulary's "Learned from your writing" and "Heard as" | drawn + word pill + Vocabulary page |
| 4 | 900–1110 | Your data, and a terminal: `sokki search`, `sokki tasks`, `hooks.toml` | Your data page + drawn |
| 5 | 1110–1260 | Community skills, "Checked by Sokki", marked **Coming soon** (no skill store exists yet; Robin: keep it as coming soon) | drawn, made-up skills |
| 6 | 1260–1350 | "Local, free, open source." sokki.org | drawn |

## Music

"Slow Rain" by Alejandro Magaña (A. M.), Mixkit, Mixkit Stock Music Free
License (web videos and ads, no attribution). The licence allows it inside
the video, not as a file of its own, so the mp3 is not in the repo:
`curl -L -o slow-rain.mp3 https://assets.mixkit.co/music/122/122.mp3`.
How it was chosen: `docs/research/demo-video-music-2026-11.md`.

On sokki.org the video autoplays muted (browsers allow sound only after a
click); "Sound on" turns it on. With reduced motion it waits for a click.

## Rebuild after a UI change

```bash
# 1. Frames from the fake app (a free port: another checkout's dev server may hold 1420)
SHOT_DIR=$PWD/video/public/shots PW_PORT=1491 bunx playwright test tests/demo-video.spec.ts
# 2. Render
(cd video && npm i && npx remotion render SokkiDemo out/demo-master.mp4 --crf=16)
# 3. Music under it, files for the site
scripts/demo/cut.sh video/out/demo-master.mp4 -m slow-rain.mp3   # → website/demo.{mp4,webm,jpg}
```

Then upload `website/demo.mp4` on github.com (drag it into any comment box,
copy the `user-attachments` URL, don't post) and put the URL at the top of
the README.

Remotion is free for individuals and companies of up to 3 people
(remotion.dev/license).
