# "Share all my recordings" went off after updates (2026-12-03)

**Task:** A tester's "Share all my recordings" was switched on twice and was
off again after a later update both times. Find out why; consents may only
change by the user's own hand.

**What sets the choices.** They live in `<app data>/voice-data/config.json`,
written only by `src-tauri/src/voice_data.rs`. Settings
(`settings_store.json`), `sokki config`, `config_watch` and the settings
migrations never touch them.

**Cause found (code, 18.11.–30.11.).** Setup had a "Your data" screen
(`onboarding/screens/Voice.tsx`, from b5cb94eed until bfa41bdcd). Its
Continue called `voice_data_set_choices(improve, support=false, buyers)`
with fresh, unticked values: it saved all three choices at once, so it
turned "Share all my recordings" (not even shown there) and the other two
off. Setup runs again for an existing install when `onboarding_completed`
is not set, or when the start-up check in `App.tsx` throws (its `catch`
starts the full setup). The tester's Mac can't be read, so which of the two
it was stays open; the counter never got a report from that install, which
fits "Help improve" being off too.

**Second way (found while reading).** `read_config` turned a file with one
unreadable field (an older or newer shape of a stored message, a cut-off
write) into "everything off", and the next save wrote that back.

**Fix.**
- No command sets the choices as a whole any more. `voice_data_set_choice(choice,
  on)` changes one; the Settings switch sends only the one the user touched.
- A file with an unreadable field keeps every field that still reads (copy
  kept as `config.json.unreadable`).
- Every change is logged: `Your data: consent changed: Support off -> on,
  by: User` (also `UserForget` for "Delete what was shared", `TestMode`).
- Tests: `voice_data::tests::a_choice_stays_until_the_user_changes_it`,
  `an_unreadable_field_does_not_turn_the_choices_off` (red before the fix),
  `tests/data-choices.spec.ts` (the switch sends only its own choice).

Nobody's switches were turned back on.
