# The calendar reminder during a recording (back-to-back meetings), 7 Dec 2026

**Task.** Robin (7 Dec 2026): "Back to back meetings: Ich krieg keinen neuen
"Meeting startet" reminder angezeigt, wäre aber nice. Das müssen wir besser
managen."

**Cause.** `src-tauri/src/meeting/reminder.rs` `wanted()` returned no rows
while a meeting recorded ("the person is in one") and marked every due row
done. So the next meeting's reminder never showed during the recording, and
not after it either (0.2.51–0.2.126).

**Options drawn** (canvas "Sokki app", page Offen, 7 Dec 2026; full Mac
screen with a running recording, made-up meetings):

| | Idea | Outcome |
|---|---|---|
| A | Same row, button "Wechseln ⌥M" with a swap icon: ends the recording, records the next, opens the call | Robin: "A an sich gut, aber 'wechseln' finde ich nicht aussagekräftig genug" |
| B | Two buttons, "Wechseln ⌥M" and "Nur Zoom" (one recording for both) | dropped: two buttons to read just before a call; title truncated |
| C | No row; the recording pill grows "Danach 10:30 … · Wechseln ⌥M" | dropped: new form for the pill |
| D | Sokki splits by itself at the start time; X keeps one recording | dropped: an overrunning meeting's end lands in the next note |

**Decision** (Robin, 7 Dec 2026): the reminder looks exactly as always and
just comes during a recording too: "Ich glaube ich würde es bevorzugen, dass
die notification die man bekommt Genua [genau] gleich aussieht wie sonst.
Sonst ist man eher verwirrt. Sie sollte halt KOMMEN, auch WENN man in nem
Meeting ist. Anderes Design: eher verwirrend als positiv."

**Built.** `wanted()` no longer hides or marks rows during a recording.
`act()` ends the running recording first (`stop_meeting`, the note is
written as after "Beenden"), then records the next meeting as its own and
opens its link; ⌥M does the same (norm D4). Ignored, the row stays until the
meeting ends. Call detection doesn't stop the new recording when the old
call lets go of the microphone (`detect.rs` `stop_decision`: the recording
isn't the one that call started).

**Tests.** `scripts/test-meeting-reminder.sh during` (Sokki Test in test
mode, `SOKKI_TEST_REMINDER_DURING=1` starts a meeting before the reminder):
the row shows during the recording, "join" ends that recording and starts a
different one, the call link would open. Numbers in the handover of branch
`claude-r/back-to-back-reminder`.
