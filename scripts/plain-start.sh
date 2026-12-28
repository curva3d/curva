#!/usr/bin/env bash
# A plain start with real input, Linux only: the app starts with no flags, typed keys reach the
# command line, the window rests when nothing happens, and it stays up until it is closed.
# Usage: scripts/plain-start.sh <curva-app binary> [output folder]
# Needs xvfb-run (run this under it), xdotool, ImageMagick (import, compare) and bash.
# Fails with a message for each check that does not hold; pictures are kept in the output folder.
set -u
APP=${1:?usage: plain-start.sh <curva-app binary> [output folder]}
OUT=${2:-${RUNNER_TEMP:-/tmp}/plain-start}
mkdir -p "$OUT/data"
fail() {
  echo "FAIL: $1" >&2
  echo "--- windows on the display:" >&2
  xdotool search --name . 2>/dev/null | while read -r w; do echo "  $w $(xdotool getwindowname "$w" 2>/dev/null)"; done >&2
  echo "--- the app process (state, CPU, age):" >&2
  ps -o pid,stat,pcpu,etime,args -p "${pid:-0}" >&2 2>/dev/null
  echo "--- X windows at the end of the wait:" >&2
  xwininfo -root -children 2>/dev/null >&2 || true
  echo "--- last lines of $OUT/app.log:" >&2
  tail -n 40 "$OUT/app.log" >&2 2>/dev/null
  kill "$pid" 2>/dev/null
  exit 1
}

XDG_DATA_HOME="$OUT/data" "$APP" > "$OUT/app.log" 2>&1 &
pid=$!

# Wait for the window (up to 150 s).
win=""
for _ in $(seq 1 150); do
  win=$(xdotool search --name Curva 2>/dev/null | head -1)
  [ -n "$win" ] && break
  kill -0 "$pid" 2>/dev/null || fail "the app exited before its window appeared (see $OUT/app.log)"
  sleep 1
done
[ -n "$win" ] || fail "no Curva window after 150 s (see $OUT/app.log)"
sleep 10
xdotool windowfocus --sync "$win" 2>/dev/null
sleep 1
import -window root "$OUT/start.png" || fail "could not take a picture of the start"

# Typed keys must reach the command line: the picture changes when "box" is typed.
xdotool type --delay 80 "box"
sleep 2
import -window root "$OUT/typed.png" || fail "could not take a picture after typing"
changed=$(compare -metric AE "$OUT/start.png" "$OUT/typed.png" null: 2>&1 | tr -dc '0-9' )
[ "${changed:-0}" -gt 200 ] || fail "typing 'box' changed nothing on screen ($changed pixels)"
xdotool key Escape
sleep 2

# Idle: the app should rest. CPU time in 15 s of doing nothing must stay under 1 s.
before=$(awk '{print $14+$15}' "/proc/$pid/stat" 2>/dev/null)
sleep 15
after=$(awk '{print $14+$15}' "/proc/$pid/stat" 2>/dev/null)
kill -0 "$pid" 2>/dev/null || fail "the app stopped while idle (see $OUT/app.log)"
[ $((after - before)) -lt 100 ] || fail "the app used $(( (after - before) ))/100 s of CPU in 15 s while idle; it should rest"

# Still up, and no panic in the log.
kill -0 "$pid" 2>/dev/null || fail "the app is not running at the end"
panics=$(grep -c panicked "$OUT/app.log")
[ "$panics" -eq 0 ] || fail "$panics panic(s) in the log (see $OUT/app.log)"

kill "$pid" 2>/dev/null
wait "$pid" 2>/dev/null
echo "PASS: plain start: window up, typing reaches the command line ($changed pixels changed), idle rest, no panic. Pictures in $OUT"
