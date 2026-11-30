# Autocorrect and addresses: "peec" in "peec.ai" (Mac, 30 Nov 2026)

**Task.** Robin, 30 Nov 2026: "peec" in "peec.ai" was offered for the dictionary. "It's a
company though, and a URL I guess - this shouldn't happen, URLS are too common for that."
Find the trigger in his data (counts only), pick the smallest rule, test it.

## Cause

Autocorrect decides a word when a word-ending character follows it: space , . ! ? ; :
The "." in "peec.ai" ended "peec" before "ai" was typed. The model had no fix, so Sokki
reported the word as "typed and left", and the dictionary pill offered it because the Mac's
spell checker doesn't know it (`dictionary_offers.jsonl`, 30 Nov 22:32: offered, then
added 10 s later). A word the model does change would have been fixed at the dot in the
same way ("lea" → "Lea" in "lea.marx@…").

Already safe before: a word right after "." "@" "/" or a letter is never taken (`may_precede`),
so "ai", "com", the part after "@" and paths were left alone. Only the part before the
first dot (or the ":" of "https:") was exposed.

## Robin's data (typing journal 26–30 Nov 2026, 1,280 messages; counts only)

Words typed right before "." or ":", by what came next, and what Sokki would do with them
(model fix with this release's model; "offer-able" = left by the model and unknown to the
Mac spell checker, de/en_US/en_GB):

| Ending, then | Times | Model would fix | Offer-able |
|---|---|---|---|
| "." then a letter or digit (domain, file, email) | 126 | 15 | 33 |
| ":" then "/" (https://) | 68 | 0 | 2 |
| "." then space | 2,171 | 18 | 71 |
| "." at the end of the message | 934 | 2 | 19 |
| ":" then space / end | 977 | 8 | 28 |

So in four days about 50 words inside addresses and file names were fixed or offered.
And 934 messages end with "word." and are sent with Enter, so the field is cleared before
any next character arrives.

## Rule (one, no threshold)

- A fix at "." or ":" is still made at once, so a typo right before the sentence-ending dot
  of a message sent with Enter stays fixed (934 such message ends in four days).
- If the very next character is a letter, a digit or "/", the word was part of an address or
  file name. Sokki puts the typed word back (`Outcome::Address`, fix list `"what":"address"`).
- A word left as typed at "." or ":" is offered for the dictionary only once the next
  character is something else (space, line break, the message sent). After a letter, digit or
  "/" it is never offered. Deleting the dot again decides nothing yet.

Considered: waiting at every "." before fixing. That is simpler, but it would lose the fix
of the last word of every message that ends with a dot and is sent with Enter.

## Tests

`crates/sokki-autocorrect/tests/typing.rs`:

| Test | Without the change |
|---|---|
| `a_domain_is_neither_fixed_nor_offered` ("peec.ai", "example.com.") | fails |
| `an_email_address_is_neither_fixed_nor_offered` ("lea@beispiel.de", "lea.marx@beispiel.de") | fails on the second; the first was already safe |
| `a_file_name_is_neither_fixed_nor_offered` ("notes.md", "https://…") | fails |
| `a_fix_at_a_dot_is_taken_back_when_an_address_goes_on` ("wroks.com") | fails |
| `a_typo_before_a_sentence_end_is_still_fixed_and_offers_wait_for_the_space` | passes: guards the sentence end |

Night run (types into the front window): `scripts/night/test-autocorrect-race.sh`, case
`url` (`examples/race.rs`): "Schau auf wroks.com und peec.ai an " in Chrome must end as
typed.

## Sources

- `~/Library/Application Support/org.sokki.app/typing_log/`, `dictionary_offers.jsonl`
  (counted 30 Nov 2026, no text copied).
- Related: `web-typos-2026-11.md`, `mac-autocorrect-2026-11.md`.
