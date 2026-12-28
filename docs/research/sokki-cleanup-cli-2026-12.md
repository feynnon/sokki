# `sokki cleanup`: the dictation cleanup for whole transcripts (28.12.2026)

**Task** (from the local-inbox session, Robin, 28.12.2026: transcribed voice
messages "lassen sich so schlecht lesen"): make the dictation cleanup usable
for any transcript from the command line, and find a part size that also works
for long ones.

**Setup:** Robin's Mac, Gemma 4 E4B through the app's llama-server, prompt and
steps as for a dictation (60 words per step), CLI built from the branch, times
include loading the model.

| Text | Words in → out | Time |
|---|---|---|
| made-up voice message, one part | 135 → 120 | 8 s |
| made-up, two parts, no repetition | 447 → 424 | 20 s |
| 9 real voice messages, one to two parts | 2,721 → 2,664 (each 95–102 %) | 139 s for all, a new start each |

**Part size: 1,800 characters** (about 280 German words). It keeps the longest
possible reply, one part without a full stop, under the 2,500-token output
limit, and a part takes about 10 s, the longest a starting meeting waits.

A text that repeats itself word for word loses the repetitions (540 → 257 with
the same message four times in a row): the prompt removes repetitions.

## Misheard words: `--web` (28.12.2026)

**Task** (Robin, 28.12.2026): "wie nach Meetings einen search agent laufen
lassen der danach sucht welche Wörter wohl gemeint waren und die dort ersetzt".

**Setup:** three made-up German voice messages (macOS voices, telephone band,
12 kbit/s Opus, pink noise; 170 words), transcribed by Sokki; set
`cleanup-cli-made-up`, sample `cleanup-cli-v1` (`docs/evals.md`). By hand 20 wrong
places. "Names" is the list of people passed with `--names`.

| | Put right | Wrong fixes | Named as unsure | Time per message |
|---|---:|---:|---:|---:|
| `--local`, no names | 0 of 20 | 0 | – | about 8 s |
| `--local`, names | 2 of 20 | 1 | – | about 8 s |
| `--web` (Sonnet), names, 2 runs | 8 and 9 of 20 | 0 | 4 and 4 | 8–14 s |

- The built-in model leaves wrong names and terms as they are, however clear
  the sentence is; only a name from `--names` helps it. This fits
  `dictation-cleanup-claude-2026-12.md` (12 of 37 against 25 of 37).
- What stays wrong with `--web`: words so far off that the sentence gives no
  hint, and little words. Places the model isn't sure of it often doesn't
  search for, though told to (1 of 5 runs did); they come back as `maybe`.
- The prompt first asked for wrong words only; asked for every word that makes
  no sense "also when you are not sure", it named four more places.

**Private names:** a made-up message with four misheard first and last names
and nobody in `--names`: none was changed or named (2 runs), the place name in
it was put right. With two people listed, their names were put right; a
surname alone comes back as `maybe`, since somebody else may have it, though
in 1 of 2 runs the cleanup after the search put it right all the same.

**Long transcripts** go to Claude in parts of 6,000 characters (about seven
minutes of speech). One made-up text, 2,326 words with 18 misheard company and
place names, three parts, two runs: 18 and 17 put right, one left as unsure,
none wrong, 60 and 54 s for everything. These names were easier than
the ones above: the sentence around each said what it is.

**Not measured:** languages other than German; `--web` on real recordings.
