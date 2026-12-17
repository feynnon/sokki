#!/bin/bash
# A simulated call without a person, in the test app ("Sokki Test",
# org.sokki.test) next to Robin's Sokki, which it never touches.
# Test mode (src-tauri/src/test_mic.rs): the microphone plays one WAV, the
# system audio another, both in real time; the app records one meeting,
# stops it, processes it and logs how long that took after the stop. No
# recording pill, no notification, no voice data, no language model (the
# note goes to a temporary folder). CPU and memory of the app are sampled
# every 5 s while it runs.
#
#   scripts/test-dictation.sh --build                 # build the test app first
#   scripts/test-meeting.sh mic.wav system.wav [hold] # 16 kHz mono WAVs; hold in s
#   NO_LIVE=1 scripts/test-meeting.sh ...             # without the live transcript (A/B)
#   NO_STREAM=1 scripts/test-meeting.sh ...           # without the live speaker stream (A/B)
#   KEEP_AUDIO_DAYS=0 scripts/test-meeting.sh ...      # sound deleted after the note: the log
#                                                      # then shows a clip from the speaker's
#                                                      # sample (meetings.speaker_sample_hours)
#   SYSTEM_DELAY=12 scripts/test-meeting.sh ...        # system audio starts 12 s late
#   DEAD_AT=20 scripts/test-meeting.sh ...             # the system audio tap goes dead at 20 s
#                                                      # (exact zeros, as on 2026-11-24) until
#                                                      # the watchdog rebuilds it
#   OUTPUT_CHANGE_AT=45 scripts/test-meeting.sh ...    # the default output changes at 45 s
#   SECOND_S=30 GAP_S=2 scripts/test-meeting.sh ...   # a second meeting while the first is processed
#   NO_YIELD=1 SECOND_S=30 scripts/test-meeting.sh ... # same, processing not yielding (A/B)
#   TITLE_AFTER=60 scripts/test-meeting.sh ...        # provisional title after 60 s, with the
#                                                     # language model and the summary on
#   TESTAPP=/path/Sokki\ Test.app scripts/test-meeting.sh ... # another build of the test app
#   SLACK=auth.json scripts/test-meeting.sh ...        # pretend the call is a Slack huddle and
#                                                      # post the notes into its thread, signed
#                                                      # in with that sokki-slack Auth file (make
#                                                      # one with `cargo run --example slack --
#                                                      # login`). Start a huddle in a TEST channel
#                                                      # first and stay in it until the post; add
#                                                      # TITLE_AFTER for a summary to post.
#                                                      # SLACK_THREAD=C…/ts: no huddle needed,
#                                                      # post into that existing test thread.
#   SLACK_FAKE=1 scripts/test-meeting.sh ...           # the same against a fake Slack on localhost
#                                                      # (scripts/fake-slack.py): no workspace, no
#                                                      # real post; checks the notes reach the thread
#   CHAT=zoom scripts/test-meeting.sh ...              # post the chat notice into the running
#                                                      # Zoom (or teams, chrome, arc, edge, brave)
#                                                      # call and watch it for "stop"; your own
#                                                      # test meeting only. Needs Accessibility
#                                                      # for Sokki Test. Add OWN_TEST_CALL=1 when
#                                                      # Robin's Sokki records that test call.
#   CHAT_ASK=post|no|settings|none scripts/test-meeting.sh ...
#                                                     # the row "Du nimmst auf · Im Teams-Chat
#                                                     # mitteilen" (chat notice "ask"), answered
#                                                     # without a window, in a pretend Teams
#                                                     # call (CHAT_CALL=teams; not installed
#                                                     # here, so nothing is posted). CHAT_TEXT
#                                                     # sets the user's own line. CHAT_ASK=window:
#                                                     # the row is built (hidden) and nobody
#                                                     # answers; it must go when the recording
#                                                     # ends before its 20 s.
#   CALENDAR=events.json scripts/test-meeting.sh ...  # a made-up calendar (SOKKI_TEST_CALENDAR)
#   HOOKS=dir scripts/test-meeting.sh ...             # run the hooks in dir/hooks.toml (HOOKS.md);
#                                                     # without it the test app runs none; its
#                                                     # own notes rest 2 s, not 30 s
#   OWN_NOTES="12=Budget?|40=Druckerei bis Fr" TITLE_AFTER=600 scripts/test-meeting.sh ...
#                                                     # type own notes during the call (at 12 s,
#                                                     # 40 s); logs the note's "Meine Notizen"
#                                                     # section. TITLE_AFTER turns the language
#                                                     # model on, for Sokki's additions.
#   NOTE_FIRST="Ideen Herbstaktion|Gutschein?" scripts/test-meeting.sh ...
#     (a note without a recording first, then "Aufnahme starten" in it)
#   PILL_CLICK_AT=5 scripts/test-meeting.sh ...       # click the recording pill 5 s into each
#                                                     # test meeting; logs which meeting page the
#                                                     # hidden window shows and how fast
#                                                     # ("Meeting page on screen … ms")
#   WITH_SCREEN=screen.mov scripts/test-meeting.sh ... # "Meeting with screen": records the real
#                                                     # screen when Sokki Test may (never asks),
#                                                     # else uses screen.mov (make one with
#                                                     # scripts/screen-eval/bench.swift); checks the
#                                                     # finished .mp4: codec, size, frame rate, MB/min.
#                                                     # The video is deleted with the temp folder.
#                                                     # With KEEP_AUDIO_DAYS=0 the video must
#                                                     # have lost its sound with the meeting's.
#   SCREEN_FAIL=denied|error|hang WITH_SCREEN=screen.mov scripts/test-meeting.sh ...
#                                                     # the screen fails as on a real Mac (not
#                                                     # allowed, capture refuses, capture never
#                                                     # answers): the meeting must still record at
#                                                     # once, and the log must say "Screen video:
#                                                     # not recorded" and raise its notice
#   SCREEN_TOGGLE=4,9,13 SCREEN=screen.mov scripts/test-meeting.sh ...
#                                                     # presses the recording pill's screen button
#                                                     # 4, 9 and 13 s into a meeting that records
#                                                     # without the screen: in, out, in again. Two
#                                                     # videos must come out, each press must answer
#                                                     # within 50 ms, and the meeting goes on
#   SCREEN_GRANT_AT=3 SCREEN_FAIL=denied WITH_SCREEN=screen.mov scripts/test-meeting.sh ...
#                                                     # the window's button without Screen Recording:
#                                                     # Sokki asks, records nothing, and starts the
#                                                     # meeting with screen by itself within 1 s of
#                                                     # the (simulated) grant 3 s later
#   SCREEN_ASK=allow SCREEN_FAIL=denied SCREEN_GRANT_AT=2 SCREEN_TOGGLE=4 SCREEN=screen.mov \
#     [SCREEN_CHECK_AFTER=1] scripts/test-meeting.sh ...
#                                                     # Screen Recording not allowed: Sokki comes
#                                                     # forward with its dialog (at launch with
#                                                     # SCREEN_CHECK_AFTER, else when the pill's
#                                                     # button is pressed), answered SCREEN_ASK,
#                                                     # the grant comes 2 s later, and the screen
#                                                     # must join the meeting by itself.
#                                                     # SCREEN_OFFERED=1: offered before (a launch
#                                                     # or setup), so the launch must stay quiet
#   SCREEN_PICK=cancel|window:Chrome WITH_SCREEN=screen.mov scripts/test-meeting.sh ...
#                                                     # macOS's picker (Robin's pick 2, 10.12.2026),
#                                                     # answered a second after it opens: "cancel"
#                                                     # must leave the meeting without its screen and
#                                                     # without an error notice; a choice must give
#                                                     # the video. Also with SCREEN_TOGGLE.
#   SCREEN_REOPEN=1 WITH_SCREEN=screen.mov scripts/test-meeting.sh ...
#                                                     # Sokki reopened by macOS after the grant: the
#                                                     # waiting meeting with screen starts at launch
#   NOTES_DIR=dir KEEP_MEETINGS=1 scripts/test-meeting.sh ... # notes in dir, kept across runs
#                                                     # (a temporary folder otherwise)
#   KEEP_MEETINGS=1 scripts/test-meeting.sh ...       # keep the test app's earlier meetings
#                                                     # (voices across meetings)
#   CALL_SPEAKERS=spans.json scripts/test-meeting.sh ... # who spoke when, as Meet's captions
#                                                     # would show it (speaker-names), for a
#                                                     # made-up call in Chrome
#   MEET_API=participants.json scripts/test-meeting.sh ... # Google Meet's participants answer
#                                                     # (made up), read instead of Google: the
#                                                     # meeting gets call_participants.json
#                                                     # (meet_api, complete) before its speakers
#                                                     # are named (call-roster)
#   NOT_A_SPEAKER="Speaker 3" UNDO=1 scripts/test-meeting.sh ...
#                                                     # "Kein Sprecher" for Speaker 3 after the
#                                                     # naming, then "Rückgängig"; logs speakers
#                                                     # and transcript lines after each
#   ADD_PERSON="Mia Sand <mia@example.com>" MAIL_DRY=1 scripts/test-meeting.sh ...
#                                                     # "+ Person" after processing: someone who
#                                                     # said nothing; logs the note's participants
#                                                     # and who would get the notes
#   NAME_SPEAKER="Speaker 2=Lena Vogt" CONSENT=1 scripts/test-meeting.sh ...
#   NAME_SPEAKER="Speaker 2=Lena Vogt <lena@example.com>;Speaker 3=Jonas Weber" \
#     MAIL_DRY=1 scripts/test-meeting.sh ...         # name several (with addresses), then press
#                                                     # "Send to everyone": logs who would get the
#                                                     # notes, sends nothing (summary on, no calendar)
#   FIX_WORD="Colibri=Kolibri" KEEP_MEETINGS=1 scripts/test-meeting.sh ...
#                                                     # correct a misheard word after processing,
#                                                     # as the card would (fix-word-in-meeting):
#                                                     # counts before and after, Undo, Wörterbuch
#   KEEP_VOICES=all scripts/test-meeting.sh ...       # answer "keep these voices?" (or "Lena Vogt,Jonas Weber")
#                                                     # name a speaker after processing, as a
#                                                     # click would (speaker-names)
#   MAIL_CHOICE=hold|send [MAIL_AUTO=0|1] [MAIL_CHOICE_AT=1] scripts/test-meeting.sh ...
#                                                      # "Nicht senden" / "Senden" said 1 s after the
#                                                      # stop, while the meeting is processed; a dry
#                                                      # mail to a made-up calendar, due 5 s after the
#                                                      # note; PASS when hold sent none and send one.
#                                                      # Processing waits 3 s before the summary,
#                                                      # so OWN_NOTES after the stop land in it
#   MAIL_TO=me@example.com scripts/test-meeting.sh ... # notes to everyone (meeting/mail.rs): the
#                                                      # summary on, a made-up calendar event
#                                                      # around the call (CALENDAR=events.json for
#                                                      # your own), the automatic send on, and every
#                                                      # mail to MAIL_TO only. Your own address only;
#                                                      # needs an account in Apple Mail and asks once
#                                                      # whether Sokki Test may control Mail.
#   LLM_PROVIDER=claude_cli scripts/test-meeting.sh ... # the summary by the person's own CLI
#                                                     # (claude_cli or codex_cli; CLI_MODEL=sonnet);
#                                                     # spends a few tokens of that subscription.
#                                                     # Gemma is linked in for the fallback.
#   REWRITE=1 LLM_PROVIDER=claude_cli CLI_PATH=... ... # after processing: "Neu" at the summary,
#                                                     # then "Vorherige zurück"
#   SUMMARY_PROMPT="…" scripts/test-meeting.sh …     # your own summary prompt (default: Sokki's)
#   COACH=1 LLM_PROVIDER=claude_cli CLI_PATH=... ...  # also wait for the coach to read the meeting
#                                                     # (scripts/test-coach.sh does the whole check)
#   LLM_PROVIDER=claude_cli CLI_PATH=/tmp/x/claude ... # a fake CLI instead (scripts/fake-llm-cli,
#                                                     # copied as claude, with its fake-cli-mode
#                                                     # file: ok, logged_out, limit, hang): no tokens
#   CLAUDE_DIRS=/tmp/x/second:… LLM_PROVIDER=claude_cli CLI_PATH=/tmp/x/claude ...
#                                                     # more Claude logins (meetings.cli_claude_config_dirs):
#                                                     # with the fake, each folder's own fake-cli-mode
#                                                     # makes it a second subscription
#
# Real recordings stay outside the repository: convert them to WAV in a
# temporary folder (ffmpeg -i mic.flac -ar 16000 -ac 1 mic.wav).
#
# Safety, after the 2026-11-19 input freeze: the app is started only with
# `open`, never its binary from a shell; nothing here runs tccutil or touches
# Robin's Sokki, its settings or its data.
set -euo pipefail

# TEST_ID/TEST_NAME: a second test app, so two sessions can test side by side.
ID="${TEST_ID:-org.sokki.test}"
NAME="${TEST_NAME:-Sokki Test}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
# Robin's settings: under the installed Sokki's bundle id.
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
SOKKI_SETTINGS="${SOKKI_SETTINGS:-$HOME/Library/Application Support/$REAL_ID/settings_store.json}"
# A copy of the test app may carry its own bundle id (a separate
# Accessibility entry); its data and log still live under $ID.
APP_ID="$(defaults read "$TESTAPP/Contents/Info" CFBundleIdentifier 2>/dev/null || echo "$ID")"
quit_test_app() {
  osascript -e "tell application id \"$APP_ID\" to quit" 2>/dev/null || true
  for _ in $(seq 1 10); do
    pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0
    sleep 0.5
  done
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" || true
}

[[ -d "$TESTAPP" ]] || { echo "No test app; run: scripts/test-dictation.sh --build" >&2; exit 1; }
[[ $# -ge 2 ]] || { echo "usage: $0 mic.wav system.wav [hold_s]" >&2; exit 1; }
abs() { echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; }
MIC="$(abs "$1")"
SYSTEM="$(abs "$2")"
LENGTH=$(afinfo "$MIC" | awk '/estimated duration/ {print $3}')
HOLD="${3:-$(echo "$LENGTH + 1" | bc)}"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
if [[ -n "${SLACK_FAKE:-}" ]]; then
  # A made-up sign-in and thread; every Slack call goes to the fake.
  FAKE_PORT="${FAKE_PORT:-47899}"
  FAKE_LOG="$WORK/fake-slack.jsonl"
  python3 -I "$(dirname "$0")/fake-slack.py" "$FAKE_PORT" "$FAKE_LOG" &
  FAKEPID=$!
  printf '{"team_id":"T0FAKE","team_name":"Test Team","user_id":"U0FAKE","access_token":"xoxp-fake-test-token","refreshed_at":%s}\n' "$(date +%s)" > "$WORK/fake-auth.json"
  SLACK="$WORK/fake-auth.json"
  SLACK_THREAD="${SLACK_THREAD:-C0FAKE/1764230000.000100}"
  SLACK_API="http://127.0.0.1:$FAKE_PORT/api/"
fi
# MAIL_CHOICE: a dry mail (written to a file, nothing leaves the Mac) to
# a made-up calendar's attendees, due 5 s after the note.
if [[ -n "${MAIL_CHOICE:-}" ]]; then
  MAIL_DRY=1
  NAME_SPEAKER="${NAME_SPEAKER:-Speaker 2=Anna Test <anna@example.com>}"
  MAIL_OUT="$WORK/mails"
  mkdir -p "$MAIL_OUT"
fi
# The test app's answer to the chat row; "window": none, the row waits.
CHAT_ANSWER="${CHAT_ASK:-}"
[[ "$CHAT_ANSWER" == window ]] && CHAT_ANSWER=""
mkdir -p "$DATA"
# Robin's settings, minus everything that reaches outside the test app.
jq --arg notes "${NOTES_DIR:-$WORK/notes}" --arg chat "${CHAT:-}" --arg mail "${MAIL_TO:-}" --arg slack "${SLACK:-}" --arg dry "${MAIL_DRY:-}" --arg ask "${CHAT_ASK:-}" --arg chattext "${CHAT_TEXT:-}" \
  --arg llm "${LLM_PROVIDER:-}" --arg climodel "${CLI_MODEL:-}" --arg clipath "${CLI_PATH:-}" --arg claudedirs "${CLAUDE_DIRS:-}" \
  --arg sprompt "${SUMMARY_PROMPT:-}" --arg mailauto "${MAIL_AUTO:-}" '.settings.onboarding_completed = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.correction_enabled = false
  | .settings.meetings.summary_enabled = ($title != "" or $mail != "" or $dry != "" or $llm != "")
  | (if $llm != "" then .settings.meetings.llm_provider = $llm | .settings.meetings.cli_model = $climodel | .settings.meetings.cli_path = $clipath else . end)
  | (if $claudedirs != "" then .settings.meetings.cli_claude_config_dirs = ($claudedirs | split(":")) else . end)
  | .settings.meetings.mail_notes_auto = (if $mailauto != "" then $mailauto == "1" else $mail != "" end)
  | .settings.meetings.chat_notice = (if $chat != "" then "always" elif $ask != "" then "ask" else "never" end)
  | .settings.meetings.chat_notice_text = $chattext
  | .settings.meetings.slack_post_huddles = ($slack != "")
  | .settings.meetings.summary_prompt = $sprompt
  | (if $keep != "" then .settings.meetings.keep_audio_days = ($keep|tonumber) else . end)
  | .settings.meetings.notes_dir = $notes' --arg keep "${KEEP_AUDIO_DAYS:-}" --arg title "${TITLE_AFTER:-}" "$SOKKI_SETTINGS" > "$DATA/settings_store.json"
rm -f "$DATA/slack_auth.json"
if [[ -n "${SLACK:-}" ]]; then
  install -m 600 "$SLACK" "$DATA/slack_auth.json"
  # The client id is built in (sokki_slack::CLIENT_ID); passing it keeps
  # older test builds working.
  SLACK_ID="$(sed -n 's/^Client ID: `\(.*\)`$/\1/p' "$(dirname "$0")/../crates/sokki-slack/SLACK_APP.md")"
fi
# NO_BUILTIN=1: no built-in model to take over from a failing CLI (the
# caller moves the test app's own copy aside), so its summary really fails.
if [[ -z "${NO_BUILTIN:-}" ]] && [[ -n "${TITLE_AFTER:-}" || -n "${MAIL_TO:-}" || -n "${MAIL_DRY:-}" || -n "${LLM_PROVIDER:-}" ]]; then
  # Sokki's downloaded language model (Gemma 4 E4B and its draft model),
  # linked, not copied.
  REAL_LLM="$HOME/Library/Application Support/$REAL_ID/meeting-models/llm"
  for f in gemma-4-E4B-it-Q4_K_M.gguf mtp-gemma-4-E4B-it.gguf; do
    [[ -f "$REAL_LLM/$f" ]] || { echo "Sokki has not downloaded the language model yet." >&2; exit 1; }
    mkdir -p "$DATA/meeting-models/llm"
    [[ -f "$DATA/meeting-models/llm/$f" ]] || ln "$REAL_LLM/$f" "$DATA/meeting-models/llm/"
  done
fi

if strings "$TESTAPP/Contents/MacOS/sokki" | grep -q /usr/bin/tccutil; then
  echo "The test app still contains tccutil; rebuild it from current meetings." >&2
  exit 1
fi
if codesign -dv "$TESTAPP" 2>&1 | grep -q "Signature=adhoc" \
  && security find-identity -p codesigning 2>/dev/null | grep -q '"Sokki Dev"'; then
  echo "The test app is signed ad hoc; rebuild it: scripts/test-dictation.sh --build" >&2
  exit 1
fi

# Never while one of Robin's real meetings records or processes.
# OWN_TEST_CALL=1: Robin's Sokki is only recording your own test call (it
# detects the call too); Robin allowed testing then (2026-11-24).
REAL_INDEX="$HOME/Library/Application Support/$REAL_ID/meetings/index.json"
if [[ -z "${OWN_TEST_CALL:-}" && -f "$REAL_INDEX" ]] && jq -e '[(if type == "array" then . else (.meetings // []) end)[]
    | select(.status.kind == "recording" or .status.kind == "processing")] | length > 0' \
    "$REAL_INDEX" >/dev/null 2>&1; then
  echo "A meeting of Robin's is recording or processing; try again later." >&2
  exit 1
fi

# A made-up calendar event around the test call, unless one was given.
if [[ -n "${MAIL_TO:-}${MAIL_CHOICE:-}" && -z "${CALENDAR:-}" ]]; then
  CALENDAR="$WORK/events.json"
  NOW=$(date +%s)
  jq -n --argjson s "$((NOW - 60))" --argjson e "$((NOW + ${HOLD%.*} + 600))" '[{
    title: "Sokki test call", start: $s, end: $e, all_day: false,
    url: "https://meet.google.com/abc-defg-hij",
    organizer: {name: "Test Organizer", email: "mailto:organizer@example.com", is_me: false, status: "accepted", kind: "person"},
    attendees: [
      {name: "Anna Test", email: "mailto:anna@example.com", is_me: false, status: "accepted", kind: "person"},
      {name: "Declined Dora", email: "mailto:dora@example.com", is_me: false, status: "declined", kind: "person"},
      {name: "Room 1", email: "mailto:room@resource.calendar.google.com", is_me: false, status: "accepted", kind: "room"}
    ]}]' > "$CALENDAR"
fi

# Dry run: a calendar with no events (an in-person meeting), so the test
# app never asks for Robin's calendar.
if [[ -n "${MAIL_DRY:-}" && -z "${CALENDAR:-}" ]]; then
  CALENDAR="$WORK/events.json"
  echo '[]' > "$CALENDAR"
fi

quit_test_app
sleep 1
if [[ -n "${SCREEN_REOPEN:-}" ]]; then
  # As if the click had asked a minute ago and macOS now reopens Sokki.
  mkdir -p "$WORK/videos"
  echo "{\"asked_at_s\":$(( $(date +%s) - 60 )),\"source_app\":\"Test\"}" > "$WORK/videos/.start_with_screen.json"
fi
# Only the test app's own meetings: a run cut short by quitting would
# otherwise be processed at this launch, next to the new one.
[[ -n "${KEEP_MEETINGS:-}" ]] || rm -rf "$DATA/meetings"
# Follow the log across rotation (a long meeting fills it several times).
EVENTS="$WORK/events.txt"
PATTERN="Meeting prompt shown|Meeting prompt withdrawn|became meeting|New note|Screen video|screen video|Hook|own note|Own notes|Silence hint|Meeting microphone|Slack|No speech|no speech|notes mailed|notes not mailed|Mail:|System audio|Call track|Meeting levels|Chat notice|meeting-chat|stopped and deleted|Test mode|Live transcript|live transcript|Live speakers|Live microphone|Live system|Meeting step|Aligned tracks|recording .* ms after|Diarized|summary later|Meeting title|dates follow|anguage model|Meeting page|Summary by|summary written again|CLI |Coach|ERROR|WARN"
# One process, so the trap ends it and nothing outlives the script.
tail -F -n0 "$LOG" > "$WORK/log.txt" 2>/dev/null &
TAILPID=$!
trap '{ kill $TAILPID ${FAKEPID:-}; wait $TAILPID ${FAKEPID:-}; } 2>/dev/null || true; rm -rf "$WORK"' EXIT
sleep 1
echo "Recording a ${HOLD}s meeting (live transcript ${NO_LIVE:+off}${NO_LIVE:-on}, speaker stream ${NO_STREAM:+off}${NO_STREAM:-on})…"
# Offered before: no launch asks again (video::OFFERED_FILE).
[[ -z "${SCREEN_OFFERED:-}" ]] || { mkdir -p "$WORK/videos"; : > "$WORK/videos/.screen_offered"; }
open -g --env SOKKI_TEST_MIC="$MIC" --env SOKKI_TEST_SYSTEM="$SYSTEM" \
  --env SOKKI_TEST_MEETING=1 --env SOKKI_TEST_HOLD_S="$HOLD" \
  ${NO_LIVE:+--env SOKKI_TEST_NO_LIVE=1} ${NO_STREAM:+--env SOKKI_TEST_NO_STREAM=1} ${SYSTEM_DELAY:+--env SOKKI_TEST_SYSTEM_DELAY_S=$SYSTEM_DELAY} \
  ${DEAD_AT:+--env SOKKI_TEST_SYSTEM_DEAD_AT_S=$DEAD_AT} ${OUTPUT_CHANGE_AT:+--env SOKKI_TEST_OUTPUT_CHANGE_AT_S=$OUTPUT_CHANGE_AT} \
  ${SECOND_S:+--env SOKKI_TEST_SECOND_S="$SECOND_S"} ${GAP_S:+--env SOKKI_TEST_GAP_S="$GAP_S"} \
  ${NOT_A_SPEAKER:+--env SOKKI_TEST_NOT_A_SPEAKER="$NOT_A_SPEAKER"} ${UNDO:+--env SOKKI_TEST_UNDO=1} \
  ${ADD_PERSON:+--env SOKKI_TEST_ADD_PERSON="$ADD_PERSON"} ${REWRITE:+--env SOKKI_TEST_REWRITE=1} \
  ${NO_YIELD:+--env SOKKI_TEST_NO_YIELD=1} ${TITLE_AFTER:+--env SOKKI_TEST_TITLE_AFTER_S="$TITLE_AFTER"} \
  ${CHAT:+--env SOKKI_TEST_CALL="$CHAT"} ${CHAT_ASK:+--env SOKKI_TEST_CALL="${CHAT_CALL:-teams}"} ${CHAT_ANSWER:+--env SOKKI_TEST_CHAT_ANSWER="$CHAT_ANSWER"} ${SLACK:+--env SOKKI_TEST_CALL=slack --env SOKKI_SLACK_CLIENT_ID="$SLACK_ID"} ${SLACK_THREAD:+--env SOKKI_TEST_SLACK_THREAD="$SLACK_THREAD"} ${SLACK_API:+--env SOKKI_TEST_SLACK_API="$SLACK_API"} \
  ${HOOKS:+--env SOKKI_HOOKS_DIR="$(abs "$HOOKS")" --env SOKKI_TEST_OWN_NOTES_QUIET_S=2} \
  ${MAIL_TO:+--env SOKKI_TEST_MAIL_TO="$MAIL_TO"} ${CALENDAR:+--env SOKKI_TEST_CALENDAR="$CALENDAR"} \
  ${MEET_API:+--env SOKKI_TEST_MEET_API="$(abs "$MEET_API")"} ${CALL_SPEAKERS:+--env SOKKI_TEST_CALL_SPEAKERS="$CALL_SPEAKERS"} ${CALL_SPEAKERS:+${CHAT:---env SOKKI_TEST_CALL=chrome}} \
  ${NAME_SPEAKER:+--env SOKKI_TEST_NAME_SPEAKER="$NAME_SPEAKER"} ${FIX_WORD:+--env SOKKI_TEST_FIX_WORD="$FIX_WORD"} ${MAIL_DRY:+--env SOKKI_TEST_MAIL_DRY=1} ${MAIL_CHOICE:+--env SOKKI_TEST_MAIL_CHOICE="$MAIL_CHOICE" --env SOKKI_TEST_MAIL_CHOICE_AT_S="${MAIL_CHOICE_AT:-1}" --env SOKKI_TEST_MAIL_DRY_OUT="$MAIL_OUT" --env SOKKI_TEST_MAIL_DELAY_S=5 --env SOKKI_TEST_BEFORE_SUMMARY_S=3} ${CONSENT:+--env SOKKI_TEST_CONSENT=1} ${KEEP_VOICES:+--env SOKKI_TEST_KEEP_VOICES="$KEEP_VOICES"} ${OWN_NOTES:+--env SOKKI_TEST_OWN_NOTES="$OWN_NOTES"} ${NOTE_FIRST:+--env SOKKI_TEST_NOTE_FIRST="$NOTE_FIRST"} \
  ${PILL_CLICK_AT:+--env SOKKI_TEST_PILL_CLICK_AT_S="$PILL_CLICK_AT"} \
  ${WITH_SCREEN:+--env SOKKI_TEST_WITH_SCREEN=1 --env SOKKI_TEST_SCREEN="$(abs "$WITH_SCREEN")" --env SOKKI_VIDEOS_DIR="$WORK/videos"} \
  ${SCREEN_FAIL:+--env SOKKI_TEST_SCREEN_FAIL="$SCREEN_FAIL"} \
  ${SCREEN_PICK:+--env SOKKI_TEST_SCREEN_PICK="$SCREEN_PICK"} \
  ${SCREEN_GRANT_AT:+--env SOKKI_TEST_SCREEN_GRANT_AT_S="$SCREEN_GRANT_AT"} \
  ${SCREEN_REOPEN:+--env SOKKI_TEST_SCREEN_REOPEN=1} \
  ${SCREEN_ASK:+--env SOKKI_TEST_SCREEN_ANSWER="$SCREEN_ASK"} \
  ${SCREEN_REAL_ASK:+--env SOKKI_TEST_SCREEN_REAL_ASK=1 --env SOKKI_VIDEOS_DIR="$WORK/videos"} \
  --env SOKKI_TEST_SCREEN_CHECK_AFTER_S="${SCREEN_CHECK_AFTER:-3600}" \
  ${SCREEN_TOGGLE:+--env SOKKI_TEST_SCREEN_TOGGLE_AT_S="$SCREEN_TOGGLE" --env SOKKI_TEST_SCREEN="$(abs "${SCREEN:-$WITH_SCREEN}")" --env SOKKI_VIDEOS_DIR="$WORK/videos"} \
  -a "$TESTAPP"

# Sample the app (and its model workers) every 5 s until processing is done.
SAMPLES="$WORK/samples.txt"
STARTED=""
LIMIT=$(echo "($HOLD + ${SECOND_S:-0} + 900) / 5" | bc)
for _ in $(seq 1 "$LIMIT"); do
  sleep 5
  grep -E "$PATTERN" "$WORK/log.txt" | grep -v "Loaded settings" > "$EVENTS" || true
  [[ -n "$STARTED" ]] || ! grep -q "Test mode: meeting starts" "$EVENTS" || STARTED=$(date +%s)
  if [[ -n "${SLACK:-}" ]]; then
    grep -qE "Slack: meeting .*(notes posted|posting failed|no huddle seen)|Test mode: (the meeting failed|the meeting didn)" "$EVENTS" && break
  elif grep -qE "Test mode: (meeting processed|the meeting failed|the meeting didn|no speech)|stopped and deleted after a stop" "$EVENTS"; then
    # The notes mail goes out after processing; wait for it (2 min at most).
    [[ -z "${MAIL_TO:-}" ]] || grep -qE "notes mailed|notes not mailed|the meeting failed" "$EVENTS" \
      || (( $(date +%s) - ${MAILWAIT:=$(date +%s)} > 120 )) || continue
    # MAIL_CHOICE: the mail is due 5 s after the note and goes at the next
    # 10 s tick; 45 s leave room for a second send that must not come.
    [[ -z "${MAIL_CHOICE:-}" ]] || (( $(date +%s) - ${CHOICEWAIT:=$(date +%s)} > 45 )) || continue
    # The screen video is finished after the note.
    [[ -z "${WITH_SCREEN:-}${SCREEN_TOGGLE:-}" ]] || grep -qE "Test mode: (screen video ready|the screen video|the meeting failed)" "$EVENTS" || continue
    # KEEP_AUDIO_DAYS=0: the video loses its sound with the meeting's (2 min at most).
    [[ -z "${WITH_SCREEN:-}" || "${KEEP_AUDIO_DAYS:-}" != 0 ]] || grep -qE "Screen video .*: sound (taken out|not taken out)" "$WORK/log.txt" \
      || (( $(date +%s) - ${MUTEWAIT:=$(date +%s)} > 120 )) || continue
    # The coach reads the meeting after the note (COACH=1); 2 min at most.
    [[ -z "${COACH:-}" ]] || grep -qE "Coach: meeting .* (read in|not read)|Coach: not reading|the meeting failed" "$EVENTS" \
      || (( $(date +%s) - ${COACHWAIT:=$(date +%s)} > 120 )) || continue
    # Hooks run after the note; wait for their runs (2 min at most).
    [[ -z "${HOOKS:-}" ]] || grep -qE "Hooks: .* on meeting.note_ready .*: |Hooks: .* skipped|the meeting failed" "$EVENTS" \
      || (( $(date +%s) - ${HOOKWAIT:=$(date +%s)} > 120 )) || continue
    break
  fi
  PIDS=$(pgrep -f "^$TESTAPP/Contents/MacOS/" | paste -sd, - || true)
  [[ -n "$PIDS" ]] || break
  # %cpu summed over the app's processes, resident memory in MB.
  { ps -o %cpu=,rss= -p "$PIDS" || true; } \
    | awk -v t="$(date +%s)" '{c+=$1; m+=$2} END {printf "%s %.0f %.0f\n", t, c, m/1024}' >> "$SAMPLES"
done
sleep 1
grep -E "$PATTERN" "$WORK/log.txt" | grep -v "Loaded settings" || true
if [[ -n "${SLACK_FAKE:-}" ]]; then
  echo "--- fake Slack received:"
  jq -c 'if .method == "files.completeUploadExternal" then {method, authed, channel: .body.channel_id, thread: .body.thread_ts, file: .body.files[0].title, comment_chars: (.body.initial_comment | length)} elif .method == "upload" then {method, bytes, first_line} else {method, authed} end' "$FAKE_LOG" 2>/dev/null || echo "(nothing)"
  if jq -e -s --arg t "${SLACK_THREAD#*/}" 'any(.method == "files.completeUploadExternal" and .authed and .body.thread_ts == $t and .body.channel_id == "C0FAKE")' "$FAKE_LOG" >/dev/null 2>&1; then
    echo "SLACK_FAKE: PASS, the notes went into thread ${SLACK_THREAD#*/}"
  else
    echo "SLACK_FAKE: FAIL, no post into the thread"; FAKE_FAILED=1
  fi
fi
if [[ -n "${HOOKS:-}" ]]; then
  # Each run's log: the hook's own output (the test's made-up data only).
  for f in "$DATA/hooks/logs/"*; do
    [[ -f "$f" && "$f" -nt "$WORK" ]] || continue
    echo "--- $f"; cat "$f"
  done
fi
if [[ -n "${MAIL_CHOICE:-}" ]]; then
  # "Nicht senden" said while processing: no mail; "Senden": exactly one,
  # also with automatic sending off (MAIL_AUTO=0).
  RESULT=PASS
  grep -q "Test mode: mail choice $MAIL_CHOICE said .*Processing" "$WORK/log.txt" \
    || { echo "MAIL_CHOICE: the choice wasn't said while the meeting was processed"; RESULT=FAIL; }
  SENT=$(grep -c "Test mode: notes would go to" "$WORK/log.txt" || true)
  FILES=$(find "$MAIL_OUT" -name '*.txt' | wc -l | tr -d ' ')
  WANT=$([[ "$MAIL_CHOICE" == send ]] && echo 1 || echo 0)
  echo "MAIL_CHOICE=$MAIL_CHOICE MAIL_AUTO=${MAIL_AUTO:-}: $SENT send(s), $FILES mail file(s), want $WANT"
  [[ "$SENT" == "$WANT" && "$FILES" == "$WANT" ]] || RESULT=FAIL
  [[ "$WANT" == 0 ]] || grep -q "^To: .*anna@example.com" "$MAIL_OUT"/*.txt || { echo "MAIL_CHOICE: the mail isn't to the made-up attendee"; RESULT=FAIL; }
  # A line typed after the stop is in the note's "Meine Notizen".
  if [[ -n "${OWN_NOTES:-}" ]]; then
    grep -q "own notes section: .*${OWN_NOTES##*=}" "$WORK/log.txt" \
      || { echo "MAIL_CHOICE: the line typed while processing isn't in the note"; RESULT=FAIL; }
  fi
  echo "MAIL_CHOICE: $RESULT"
  [[ $RESULT == PASS ]] || FAKE_FAILED=1
fi
if [[ -n "${SCREEN_REOPEN:-}" ]]; then
  RESULT=PASS
  grep -q "Sokki reopened; meeting .* with screen started" "$WORK/log.txt" || { echo "SCREEN_REOPEN: the waiting meeting didn't start at launch"; RESULT=FAIL; }
  grep -q "Test mode: screen video ready" "$WORK/log.txt" || { echo "SCREEN_REOPEN: no video"; RESULT=FAIL; }
  [[ ! -e "$WORK/videos/.start_with_screen.json" ]] || { echo "SCREEN_REOPEN: the waiting start is still there"; RESULT=FAIL; }
  echo "SCREEN_REOPEN: $RESULT"
  [[ $RESULT == PASS ]] || FAKE_FAILED=1
elif [[ -n "${SCREEN_GRANT_AT:-}" && -z "${SCREEN_ASK:-}" ]]; then
  # Nothing records while Sokki waits; once allowed, the meeting with screen
  # starts by itself and its video comes out.
  RESULT=PASS
  grep -q "would ask macOS now" "$WORK/log.txt" || { echo "SCREEN_GRANT: Sokki didn't ask"; RESULT=FAIL; }
  WAIT=$(sed -n 's/.*the waiting meeting with screen records \([0-9.]*\)s after the click.*/\1/p' "$WORK/log.txt" | head -1)
  if [[ -z "$WAIT" ]]; then echo "SCREEN_GRANT: the meeting never started"; RESULT=FAIL
  else echo "SCREEN_GRANT: allowed after ${SCREEN_GRANT_AT}s, recording ${WAIT}s after the click"
    (( $(echo "$WAIT < $SCREEN_GRANT_AT + 1" | bc) )) || { echo "SCREEN_GRANT: started more than 1 s after the grant"; RESULT=FAIL; }
  fi
  grep -q "Screen video .*: recording with meeting" "$WORK/log.txt" || { echo "SCREEN_GRANT: the screen didn't record"; RESULT=FAIL; }
  grep -q "Test mode: screen video ready" "$WORK/log.txt" || { echo "SCREEN_GRANT: no video"; RESULT=FAIL; }
  echo "SCREEN_GRANT_AT=$SCREEN_GRANT_AT: $RESULT"
  [[ $RESULT == PASS ]] || FAKE_FAILED=1
elif [[ -n "${SCREEN_ASK:-}" ]]; then
  # Sokki asks by itself; once allowed, the screen joins the meeting.
  RESULT=PASS
  grep -E "Screen video: (asking to allow|Screen Recording (question|at launch|allowed))|would ask macOS|Screen Recording allowed|screen joins" "$WORK/log.txt" | sed 's/.*\]\[INFO\] //'
  if [[ -n "${SCREEN_CHECK_AFTER:-}" && -n "${SCREEN_OFFERED:-}" ]]; then
    grep -q "offered before: not asking again" "$WORK/log.txt" || { echo "SCREEN_ASK: no quiet launch"; RESULT=FAIL; }
    ! grep -q "asking to allow Screen Recording (Launch)" "$WORK/log.txt" || { echo "SCREEN_ASK: asked at launch again"; RESULT=FAIL; }
  elif [[ -n "${SCREEN_CHECK_AFTER:-}" ]]; then
    grep -q "Screen Recording at launch: not allowed" "$WORK/log.txt" || { echo "SCREEN_ASK: no check at launch"; RESULT=FAIL; }
    grep -q "asking to allow Screen Recording (Launch)" "$WORK/log.txt" || { echo "SCREEN_ASK: didn't ask at launch"; RESULT=FAIL; }
  else
    grep -q "asking to allow Screen Recording (Meeting" "$WORK/log.txt" || { echo "SCREEN_ASK: the pill's button didn't ask"; RESULT=FAIL; }
  fi
  grep -q "dialog answered \"$SCREEN_ASK\"" "$WORK/log.txt" || { echo "SCREEN_ASK: not answered $SCREEN_ASK"; RESULT=FAIL; }
  if [[ $SCREEN_ASK == allow ]]; then
    grep -q "would ask macOS for Screen Recording now" "$WORK/log.txt" || { echo "SCREEN_ASK: didn't ask macOS"; RESULT=FAIL; }
    grep -q "Test mode: screen video ready" "$WORK/log.txt" || { echo "SCREEN_ASK: no video"; RESULT=FAIL; }
  else
    ! grep -q "would ask macOS for Screen Recording now" "$WORK/log.txt" || { echo "SCREEN_ASK: asked macOS after 'later'"; RESULT=FAIL; }
  fi
  grep -q "Test mode: meeting processed" "$WORK/log.txt" || { echo "SCREEN_ASK: the meeting wasn't processed"; RESULT=FAIL; }
  echo "SCREEN_ASK=$SCREEN_ASK${SCREEN_CHECK_AFTER:+ (at launch)}${SCREEN_OFFERED:+ (offered before)}: $RESULT"
  [[ $RESULT == PASS ]] || FAKE_FAILED=1
elif [[ -n "${SCREEN_PICK:-}" && -z "${SCREEN_TOGGLE:-}" ]]; then
  # macOS's picker: closed means no screen and no error; a choice, a video.
  RESULT=PASS
  MS=$(sed -n 's/.*Test mode: first meeting recording \([0-9.]*\) ms after the click.*/\1/p' "$WORK/log.txt" | head -1)
  [[ -n "$MS" ]] && (( $(echo "$MS < 1000" | bc) )) || { echo "SCREEN_PICK: no recording within 1 s of the click ($MS)"; RESULT=FAIL; }
  if [[ "$SCREEN_PICK" == cancel ]]; then
    grep -q "picker closed; meeting .* goes on without the screen" "$WORK/log.txt" || { echo "SCREEN_PICK: no 'picker closed' line"; RESULT=FAIL; }
    ! grep -q "Screen video: not recorded" "$WORK/log.txt" || { echo "SCREEN_PICK: closing the picker was reported as a failure"; RESULT=FAIL; }
    ! grep -q "Test mode: notice ScreenNotRecorded" "$WORK/log.txt" || { echo "SCREEN_PICK: closing the picker raised a notice"; RESULT=FAIL; }
    ! grep -q "Test mode: screen video ready" "$WORK/log.txt" || { echo "SCREEN_PICK: a video after closing the picker"; RESULT=FAIL; }
  else
    grep -q "chosen in macOS's picker (test): ${SCREEN_PICK%%:*}" "$WORK/log.txt" || { echo "SCREEN_PICK: the choice wasn't taken"; RESULT=FAIL; }
    grep -q "Test mode: screen video ready" "$WORK/log.txt" || { echo "SCREEN_PICK: no video"; RESULT=FAIL; }
  fi
  grep -q "Test mode: meeting processed" "$WORK/log.txt" || { echo "SCREEN_PICK: the meeting wasn't processed"; RESULT=FAIL; }
  echo "SCREEN_PICK=$SCREEN_PICK: $RESULT"
  [[ $RESULT == PASS ]] || FAKE_FAILED=1
elif [[ -n "${SCREEN_TOGGLE:-}" ]]; then
  # In, out, in: one video per stretch with the screen in.
  RESULT=PASS
  PRESSES=$(echo "$SCREEN_TOGGLE" | tr ',' '\n' | grep -c .)
  WANT=$(( (PRESSES + 1) / 2 ))
  grep "Test mode: screen button pressed" "$WORK/log.txt" | sed 's/.*Test mode: //'
  GOT_PRESSES=$(grep -c "Test mode: screen button pressed" "$WORK/log.txt" || true)
  (( GOT_PRESSES == PRESSES )) || { echo "SCREEN_TOGGLE: $GOT_PRESSES of $PRESSES presses"; RESULT=FAIL; }
  SLOW=$(sed -n 's/.*Test mode: screen button pressed.*(\([0-9.]*\) ms).*/\1/p' "$WORK/log.txt" | awk '$1 > 50' | head -1)
  [[ -z "$SLOW" ]] || { echo "SCREEN_TOGGLE: a press took $SLOW ms"; RESULT=FAIL; }
  grep -q "Screen video .*: taken out of meeting .*, which goes on" "$WORK/log.txt" || (( PRESSES < 2 )) || { echo "SCREEN_TOGGLE: no 'taken out' line"; RESULT=FAIL; }
  GOT=$(grep -c "Test mode: screen video ready" "$WORK/log.txt" || true)
  (( GOT == WANT )) || { echo "SCREEN_TOGGLE: $GOT videos, want $WANT"; RESULT=FAIL; }
  for v in $(sed -n 's/.*Test mode: screen video ready .*after the stop: \(.*\.mp4\) (.*/\1/p' "$WORK/log.txt" | tr ' ' '?'); do
    v=${v//\?/ }
    [[ -f "$v" ]] || { echo "SCREEN_TOGGLE: missing $v"; RESULT=FAIL; continue; }
    AUDIO=$(ffprobe -v error -select_streams a -show_entries stream=duration -of csv=p=0 "$v" | head -1)
    echo "Screen video: $(basename "$v"): $(ffprobe -v error -show_entries format=duration -of csv=p=0 "$v") s, audio ${AUDIO:-none}"
    # A screen added late cuts the sound before it (FLAC tracks once came
    # back empty from about 8 s in, 7.12.2026).
    [[ -n "$AUDIO" ]] || { echo "SCREEN_TOGGLE: $(basename "$v") has no sound"; RESULT=FAIL; }
  done
  grep -q "Test mode: meeting processed" "$WORK/log.txt" || { echo "SCREEN_TOGGLE: the meeting wasn't processed"; RESULT=FAIL; }
  echo "SCREEN_TOGGLE=$SCREEN_TOGGLE: $RESULT"
  [[ $RESULT == PASS ]] || FAKE_FAILED=1
elif [[ -n "${SCREEN_FAIL:-}" ]]; then
  # The meeting records anyway, and the failure is logged and shown.
  RESULT=PASS
  MS=$(sed -n 's/.*Test mode: first meeting recording \([0-9.]*\) ms after the click.*/\1/p' "$WORK/log.txt" | head -1)
  if [[ -z "$MS" ]]; then echo "SCREEN_FAIL: no recording"; RESULT=FAIL
  elif (( $(echo "$MS > 1000" | bc) )); then echo "SCREEN_FAIL: recording only $MS ms after the click"; RESULT=FAIL
  else echo "SCREEN_FAIL: recording $MS ms after the click"; fi
  grep -qE "Screen video: not recorded for meeting .*\((not_allowed|start|timeout)\)" "$WORK/log.txt" || { echo "SCREEN_FAIL: no 'Screen video: not recorded' line"; RESULT=FAIL; }
  grep -q "Test mode: notice ScreenNotRecorded" "$WORK/log.txt" || { echo "SCREEN_FAIL: no notice"; RESULT=FAIL; }
  grep -q "Test mode: a problem report would go now" "$WORK/log.txt" || { echo "SCREEN_FAIL: no problem report"; RESULT=FAIL; }
  echo "SCREEN_FAIL=$SCREEN_FAIL: $RESULT"
  [[ $RESULT == PASS ]] || FAKE_FAILED=1
elif [[ -n "${WITH_SCREEN:-}" ]]; then
  VIDEO=$(sed -n 's/.*Test mode: screen video ready .*after the stop: \(.*\.mp4\) (.*/\1/p' "$WORK/log.txt" | tail -1)
  if [[ -f "$VIDEO" ]]; then
    ffprobe -v error -count_packets -show_entries stream=codec_type,codec_name,width,height,nb_read_packets,channels,sample_rate:format=duration,size \
      -of json "$VIDEO" | jq -r --argjson tracks "$([[ "${KEEP_AUDIO_DAYS:-}" == 0 ]] && echo 0 || echo 1)" '
      (.format.duration|tonumber) as $d | (.format.size|tonumber) as $b
      | (.streams[] | select(.codec_type=="video")) as $v
      | "Screen video: \($v.codec_name) \($v.width)x\($v.height), \($v.nb_read_packets) frames in \($d|floor) s (\(($v.nb_read_packets|tonumber)/$d*100|floor/100) fps on average), \($b) bytes = \($b/1e6/$d*60*100|floor/100) MB per minute; audio tracks: \([.streams[]|select(.codec_type=="audio")|"\(.codec_name) \(.channels)ch \(.sample_rate) Hz"]|join(", "))",
        (if $v.codec_name != "hevc" then "FAIL: video codec is \($v.codec_name), not hevc" else empty end),
        (if ($v.height|tonumber) > 1080 then "FAIL: \($v.height) pixels high, more than 1080" else empty end),
        (if ([.streams[]|select(.codec_type=="audio")]|length) != $tracks then "FAIL: not \($tracks) audio track(s)" else empty end)'
    ls "$(dirname "$VIDEO")"
  else
    echo "FAIL: no screen video"
  fi
fi
if [[ -s "$SAMPLES" && -n "$STARTED" ]]; then
  awk -v stop="$(echo "$STARTED + $HOLD" | bc)" '{
      if ($1 < stop) { n++; c+=$2; if ($2>cmax) cmax=$2; if ($3>mmax) mmax=$3 }
      else { pn++; pc+=$2; if ($2>pcmax) pcmax=$2; if ($3>pmmax) pmmax=$3 } }
    END {
      if (n) printf "During the call: CPU mean %.0f%%, max %.0f%%; memory max %d MB (%d samples)\n", c/n, cmax, mmax, n;
      if (pn) printf "After the stop:  CPU mean %.0f%%, max %.0f%%; memory max %d MB (%d samples)\n", pc/pn, pcmax, pmmax, pn }' "$SAMPLES"
fi
quit_test_app
[[ -z "${FAKE_FAILED:-}" ]]
