# Dictation cleanup: Gemma loaded without a dictation (3.12.2026)

**Task** (from the dictation-2s session, 3.12.2026): since 0.2.107 Robin's
Sokki loaded the dictation cleanup model (Gemma 4 E4B, ~5 GB, llama-server)
about once an hour without a dictation and stopped it 120 s later ("no
dictation for 120 s"). Find the trigger and load the model only for a
dictation.

## Cause

The phone keyboard pings the paired Mac **every time it opens**, to type as
well as to dictate (`SokkiVoice.prepare` → `nativeLinkUp` → `Request::Ping`,
since 26.11.2026). On a Ping the Mac loaded the speech model (Parakeet) and,
through `dictation_cleanup::warm_for_phone`, Gemma. So not new in 0.2.107: it
dates from the phone link's cleanup (6b5d33d16, 26.11.).

Evidence in Robin's log (`sokki.log`, 3.12., times UTC as logged): each
Gemma start followed a Parakeet load in the same second, with no other line
in between, which is exactly the Ping handler. Ping itself logged nothing,
and neither did the cleanup start. Ruled out: shortcut presses, word learning,
hear test, reminders, sleep, settings reload. None of them calls
`Engine::warm` (its only callers were `begin_with` and `warm_for_phone`).

| | count |
|---|---|
| Gemma loads on 3.12., 06:19–11:00 UTC | 10 |
| of those followed by a dictation | 1 (a 5.5 s phone dictation, 09:10) |
| load time each | 4.1–7.2 s, ~5 GB held for 120 s |

## Fix

- `phone_link::ping_readies`: a Ping loads the speech model only (0.7 GB,
  0.3–0.5 s), so a dictation that follows can still run on the Mac. Gemma
  starts with the phone dictation itself (`begin_for_phone`), as it does for
  a dictation on the Mac. `warm_for_phone` stays in, switched off.
- `Engine::warm(reason)`: every start of the model logs
  `Dictation cleanup: starting the model: <reason>` (a dictation started /
  a phone dictation started / the phone keyboard opened).

Cost: the phone dictation now loads Gemma while it is spoken. In Sokki Test,
6.6 s made-up dictation, Gemma cold: loaded 4.1–5.4 s after the start,
cleaned 1.55–1.68 s after the transcript, done 1.77–1.88 s after the stop.
Robin's 09:10 dictation, Gemma already loaded by the Ping: 1.44 s. A very
short dictation from a cold disk (12.4 s load) can wait longer, at most
`FINISH_TIMEOUT` (20 s), then goes in uncleaned.

## Tests

- Unit: `meeting::phone_link::tests::a_ping_loads_the_speech_model_only`,
  failed before (`cleanup: true`), passes after.
- Sokki Test, in the background: `scripts/night/test-phone-ping-warm.sh`
  (a made-up phone paired, the sokki-link `ping` and `dictate` examples).
  Ping + 20 s: speech model loaded, no Gemma. Phone dictation: Gemma starts
  ("a phone dictation started"), dictation cleaned. PASS, 3.12.2026.
