# Typo rules from what Sokki learned (3 Dec 2026)

**Task.** Robin, 3 Dec 2026: the typo algorithm needs too much help; Sokki learned "claude → Claude"
by hand, and "LErnbar → Lernbar" should be a general rule. Look at what Sokki learned on his Mac
and find general rules, so fewer words are learned one by one; and find out whether a ready list
of German words made from English ("eingedeutschte" words) exists. Then: "probier das aus gegen
alle meine historischen Daten".

## What Sokki learned, by kind

Source: the app's `word_judge.jsonl` (165 verdicts, 30 Nov – 3 Dec), the third word-learning
check (64 words) and `autocorrect_fixes.jsonl` (1,003 entries). Counts only.

| Kind | Count |
|---|---|
| Typos the judge learned as pairs | 63 |
| … one slip from the meant word (swap 14, letter missing 19, extra 13, wrong 4, space missing 3) | 53 (84 %) |
| … only the case (Shift held too long) | 3 |
| … several slips | 7 |
| New words the judge added | 77 |
| … an English stem with a German ending (tracken, shippen, gemerged) | 20 |
| … two known words (Testflow, Beispielworkflows) | 18 |
| Fixes autocorrect knew but didn't apply ("edit not seen typed", KNOWN_ISSUES M10) | 256 of 881 (29 %) |

"claude → Claude" was in the model already; the pair learned that day was a swap ("cladue"), which
the model left because it wasn't sure in that sentence.

## Rules built (crates/sokki-typos, `Rules`, all on)

1. **Shift held one letter too long** (`shift_slip`): UNterlagen → Unterlagen, mInuten → Minuten.
   Two capitals then lower case (or lower, capital, lower case) become first letter as typed, rest
   lower case, if that is a word or the model fixes it. Not for one lower-case letter (VCs, IDs)
   or forms the dictionaries spell so (iPhone). Word processors have done this for decades
   ("Correct TWo INitial CApitals"). Word learning never takes such a word
   (`sokki-journal` `learn::shift_slip`, two capitals only, so brands like eGym stay learnable).
2. **English verbs in German form** (`denglish`): the existing check (stem + en/st/et/te/ten,
   ge-…-t) also takes a doubled consonant (shipp-en), a dropped e (merg-en from merge), ge-…-ed
   (gemerged), the endings e and t (tagge, droppt), and a separable prefix (an-ping-en). A tripled
   letter is never such a word (bittte). Autocorrect hands such a word to neither the word judge
   nor the Wörterbuch (`Typos::english_word`, `sokki-autocorrect`).
3. **A built word one slip from a much commoner word is a typo** (`near_common`): a form the
   model accepted only because it builds it from parts (erwratet, verlagnen, außerdam) competes
   with a dictionary word one slip away that is at least zipf 4.5 and 1.5 commoner. Only for forms
   the web doesn't write (zipf 0), not for verb stems (setz, erstell) or a word plus "s" (wenns):
   without those limits it changed 43 more of Robin's real words (habs, aufm, nen, iwie).

## Replay on everything typed

`scripts/typo-rules/replay.py`: the Mac model over `maintainer-typing` texts (46,647 words), the
Mac journal's typed spans (39,879 words, 26 Nov – 3 Dec) and the phone journal (2,521 words),
scored against every label (`scripts/typo-rules/labels.py`: Robin's typo labels, the
`llm-word-judge` truth and the app judge's verdicts; 1,036 words). Words: private run files
in `$SOKKI_EVALS/runs/typo-rules/`.

| | Before | Shift | English verbs | Near common | All three |
|---|---|---|---|---|---|
| Typos fixed right (of 519) | 332 | 333 | 332 | 337 | **338** |
| Typos fixed to a wrong word | 6 | 6 | 6 | 6 | 6 |
| Labelled real words changed (of 2,901) | 46 | 46 | 46 | 46 | **46** |
| Capital-only changes, unlabelled | 1,380 | 1,432 | 1,380 | 1,380 | 1,432 |
| Other changes, unlabelled | 146 | 148 | 146 | 150 | 152 |

The 45 new distinct changes, checked by hand: 39 Shift slips (38 right, 1 unclear), 6 others:
3 right (two letters swapped, one wrong letter, Shift slip plus a typo), 2 wrong (a colloquial
short form became a common word; a German word misspelled the English way became the English
word), 1 unclear.

**Word judge and learning** (`scripts/typo-rules/known.py`, `english` mode): English verbs in German
form now skip the judge: 24 of Robin's 622 labelled real words, 2 of 419 labelled typos (a
misspelled plural, one past participle missing a letter; the judge would have fixed both).

**Bolder fixing, measured and dropped.** The share the best word needs (`TAU`, 0.95) lowered:

| TAU | Typos fixed right | Real words changed | Unlabelled changes | Wrong fixes |
|---|---|---|---|---|
| 0.95 | 338 | 46 | 151 | 6 |
| 0.9 | 351 | 76 | 194 | 10 |
| 0.8 | 368 | 111 | 232 | 10 |
| 0.7 | 378 | 142 | 264 | 11 |

Each typo more costs two or more real words; the rest stays with the word judge.

## A ready list of German words made from English?

| Source | Size | Use |
|---|---|---|
| German Wiktionary, category "Entlehnung aus dem Englischen (Deutsch)" (CC BY-SA, conjugation tables) | 2,754 entries (API, 3 Dec 2026) | 7 of Robin's 18 such verbs are in it (tracken, triggern, taggen, spawnen, droppen, forwarden, anpingen); 11 are not (shippen, mergen, leveragen, revoken, predicten, …) |
| kaikki.org (Wiktionary as JSON, with inflected forms; from the English Wiktionary) | all German | the way to get the forms if the list is used |
| wordfreq (CC BY-SA 4.0) | large | already the model's frequency table source |
| VDS Anglizismen-Index | ~7,500–8,000 | no open licence; the 2004 list forbids commercial copies |

A list covers about a third; the rule covers all 20 and new ones. Not added.

## Not done

- The phone keyboard (`Typos.kt`, `typo_model.py`) has none of the three rules; `tools/parity.py`
  now differs on these words.

Sources: support.microsoft.com/en-us/Word/autocorrect-options,
learn.microsoft.com/en-us/office/vba/api/word.autocorrect.correctinitialcaps,
de.wiktionary.org/wiki/Kategorie:Entlehnung_aus_dem_Englischen_(Deutsch),
kaikki.org/dictionary/rawdata.html, github.com/tatuylonen/wiktextract, pypi.org/project/wordfreq,
uepo.de/2013/05/23/der-anglizismen-index-des-vds-ein-nutzliches-werkzeug-zur-vermeidung-uberflussiger-anglizismen/,
silo.tips/download/die-vds-anglizismenliste-2004.
