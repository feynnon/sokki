#!/bin/bash
# How long a dictation takes from the stop to the paste, in test apps
# (scripts/test-dictation.sh), idle and under a synthetic load. Prints one
# line per run and writes the transcript of each run for an accuracy check.
#
#   scripts/bench-dictation-speed.sh "Sokki Test:org.sokki.test" "Sokki Test Fast:org.sokki.test.fast"
#
# Each variant is "App Name:bundle.id[:chunks[:threads]]": chunks is the
# dictation's live chunk sizes "target,max,min" in seconds
# (SOKKI_TEST_CHUNK_S), threads the speech session's CPU threads
# (SOKKI_TEST_DECODE_THREADS, 0 = the library's default). Empty fields keep
# the app's own choice.
#
#   WAV=...      the dictation (default $SOKKI_EVALS/dictation-2s/dictation-de-2min.wav)
#   REPS=3       runs per app and load
#   LOADS="idle cpu gpu"   which loads to run:
#                idle: nothing extra
#                cpu:  one busy loop per core (`yes`), like a release build
#                gpu:  Sokki's Gemma 4 E4B generating without pause in a
#                      llama-server of its own, like a Gemma bench
#   CLEANUP=1    with the dictation cleanup (default off: transcription only)
#
# A heavy job: run it through ~/.local/bin/build-slot.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
EVALS="${SOKKI_EVALS:-$HOME/sokki-evals}"
WAV="${WAV:-$EVALS/dictation-2s/dictation-de-2min.wav}"
REPS="${REPS:-3}"
LOADS="${LOADS:-idle cpu gpu}"
OUT="${OUT:-$EVALS/runs/dictation-speed/$(date +%Y%m%d-%H%M)}"
mkdir -p "$OUT"
[[ $# -ge 1 ]] || { echo "usage: $0 'App Name:bundle.id' ..." >&2; exit 2; }

LOAD_PIDS=()
stop_load() {
  for p in ${LOAD_PIDS[@]+"${LOAD_PIDS[@]}"}; do
    pkill -TERM -P "$p" 2>/dev/null || true
    kill -TERM "$p" 2>/dev/null || true
  done
  LOAD_PIDS=()
}
trap stop_load EXIT

start_load() {
  case "$1" in
    idle) ;;
    cpu)
      for _ in $(seq 1 "$(sysctl -n hw.ncpu)"); do
        yes >/dev/null &
        LOAD_PIDS+=($!)
      done
      ;;
    gpu)
      local server="$HOME/Applications/Sokki Test.app/Contents/Resources/resources/llm/llama-server"
      local model="$HOME/Library/Application Support/org.sokki.app/meeting-models/llm/gemma-4-E4B-it-Q4_K_M.gguf"
      "$server" -m "$model" -ngl 99 --host 127.0.0.1 --port 18765 -c 4096 \
        >"$OUT/llama-load.log" 2>&1 &
      LOAD_PIDS+=($!)
      for _ in $(seq 1 120); do
        curl -s -o /dev/null http://127.0.0.1:18765/health && break
        sleep 0.5
      done
      (
        while true; do
          curl -s -o /dev/null http://127.0.0.1:18765/completion \
            -d '{"prompt":"Schreibe eine lange Geschichte über einen Garten im Frühling.","n_predict":400}' || sleep 1
        done
      ) &
      LOAD_PIDS+=($!)
      sleep 3
      ;;
  esac
}

echo "variant	load	run	audio_s	transcription_s	stop_to_paste_s	chunks_while_recording	runs_over_30s_after_stop" | tee "$OUT/results.tsv"
for load in $LOADS; do
  start_load "$load"
  for rep in $(seq 1 "$REPS"); do
    for app in "$@"; do
      IFS=: read -r name id chunk threads <<<"$app"
      label="$name${chunk:+ chunks $chunk}${threads:+ threads $threads}"
      log="$HOME/Library/Logs/$id/sokki.log"
      from=$(($(stat -f %z "$log" 2>/dev/null || echo 0) + 1))
      TEST_NAME="$name" TEST_ID="$id" CHUNK="${chunk:-}" THREADS="${threads:-}" CLEANUP="${CLEANUP:-}" \
        "$REPO/scripts/test-dictation.sh" "$WAV" >/dev/null 2>&1 || true
      # The app rotates its log at 2 MB: then the run starts in the newest
      # rotated file.
      if (( $(stat -f %z "$log") + 1 < from )); then
        rotated="$(ls -t "$(dirname "$log")"/sokki_*.log | head -1)"
        run="$(tail -c +"$from" "$rotated"; cat "$log")"
      else
        run="$(tail -c +"$from" "$log")"
      fi
      line="$(grep -E "Transcription completed in .* of audio" <<<"$run" | tail -1 || true)"
      trans="$(sed -nE 's/.*completed in ([0-9.]+)s for ([0-9.]+)s.*/\1/p' <<<"$line")"
      audio="$(sed -nE 's/.*completed in ([0-9.]+)s for ([0-9.]+)s.*/\2/p' <<<"$line")"
      paste="$(grep -E "Test mode, not pasted" <<<"$run" | tail -1 | sed -nE 's/.*\(([0-9.]+)(m?s) after the stop\).*/\1 \2/p' \
        | awk '{ if ($2 == "ms") printf "%.3f", $1/1000; else printf "%.3f", $1 }' || true)"
      chunks="$(grep -oE "[0-9]+ of [0-9]+ chunks were decoded while recording" <<<"$run" | tail -1 || true)"
      stop_line="$(grep -nE "TranscribeAction::stop called" <<<"$run" | tail -1 | cut -d: -f1)"
      long_runs="$(tail -n +"${stop_line:-1}" <<<"$run" | grep -cE "long-form: [0-9]+ scan blocks" || true)"
      { grep -E "Test mode, not pasted" <<<"$run" || true; } | tail -1 | sed -E 's/.*after the stop\): //' \
        >"$OUT/${label//[ ,]/_}-$load-$rep.txt"
      printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" "$label" "$load" "$rep" "$audio" "$trans" "$paste" "${chunks:-0}" "$long_runs" \
        | tee -a "$OUT/results.tsv"
    done
  done
  stop_load
done
echo "Results: $OUT/results.tsv"
