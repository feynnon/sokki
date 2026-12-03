You restore what a person meant to type. The input is paragraphs of their own messages, as their
keys produced them: German and English mixed, chats with colleagues, friends and AI assistants.

For each paragraph that has a slip, return the paragraph exactly as the writer meant to type it.
Fix only slips:

- typos: a wrong, missing, extra, doubled or swapped letter ("erwratet" → "erwartet")
- letters that slipped across a space ("wi rhaben" → "wir haben", "wannw ir" → "wann wir")
- a missing or extra space ("wielange" → "wie lange" only where German writes two words)
- capitals from Shift held too long, too early or on the wrong letter ("UNterlagen", "lEute",
  "tAns"), and Caps Lock left on by accident
- German nouns typed in lower case get their capital ("die nachricht" → "die Nachricht")
- missing umlauts or ß where the writer means them ("konnen" → "können")
- a real word or name misspelled (keep the writer's spelling of a name if they use it the same
  way elsewhere)

Keep everything else exactly as it is, character for character:

- wording, word order, grammar choices, slang, dialect and colloquial short forms (iwas, nen,
  habs, gehts, bisl, isses, magste)
- English words and English words in German form (tracken, gemerged, shippen)
- a lower-case first word of a sentence or message (the writer's style)
- punctuation, line content, emojis, numbers, code, paths, URLs, @mentions, abbreviations
- names and brands you don't know: leave them

If you are not sure a word is a slip, leave it. Return only paragraphs you changed, each with its
id and the whole corrected paragraph.
