#!/usr/bin/env bash
# Starts a night test detached from the agent that launches it: its own
# process session (setsid), so it survives the agent's turn ending (9.12.:
# a `nohup … &` run died with the turn), and it waits until AT (HH:MM, the
# next time that clock time comes) before it starts.
#   scripts/night/start-detached.sh 23:00 LOG -- env VAR=… scripts/night/test-x.sh
set -euo pipefail
at=$1 log=$2; shift 3
now=$(date +%s)
start=$(date -j -f "%Y-%m-%d %H:%M" "$(date +%Y-%m-%d) $at" +%s)
[ "$start" -gt "$now" ] || start=$((start + 86400))
mkdir -p "$(dirname "$log")"
python3 -c 'import os,sys,time
os.setsid()
time.sleep(int(sys.argv[1]))
os.execvp(sys.argv[2], sys.argv[2:])' "$((start - now))" "$@" >> "$log" 2>&1 < /dev/null &
echo "started pid $!, runs at $(date -r "$start" '+%F %H:%M'), log $log"
