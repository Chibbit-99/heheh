#!/usr/bin/env bash
# Repeats the desktop smoke test's "navigates" scenario, each run under its own Xvfb and with the
# test's own disposable profile. Usage: loop.sh <out> <plain|watch> <runs>
# plain: nothing else runs. load: one busy loop per CPU runs alongside, like a slow runner. watch: also snapshots the profile and the screen, kept for failed runs.
set -u
out="$1"; mode="$2"; runs="$3"
mkdir -p "$out"
results="$out/loop-$mode.txt"
: > "$results"
for i in $(seq 1 "$runs"); do
  log="$out/loop-$mode-$i.log"
  watch="$out/watch-$mode-$i"
  start=$(date +%s.%N)
  if [ "$mode" = watch ]; then
    mkdir -p "$watch"
    xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' bash -c '
      watch="$1"
      (
        last=""
        while :; do
          now=$(date +%s%3N)
          for p in /tmp/.tmp*/profile.json; do
            [ -f "$p" ] || continue
            sum=$(md5sum "$p" 2>/dev/null | cut -c1-32)
            if [ -n "$sum" ] && [ "$sum" != "$last" ]; then cp "$p" "$watch/p-$now.json" 2>/dev/null; last="$sum"; fi
          done
          import -window root -resize 50% "$watch/s-$now.png" 2>/dev/null
          sleep 0.15
        done
      ) &
      watcher=$!
      cargo test --locked --features desktop --test desktop_smoke -- --ignored --test-threads=1 --nocapture navigates
      status=$?
      kill $watcher 2>/dev/null
      exit $status' _ "$watch" > "$log" 2>&1
  elif [ "$mode" = load ]; then
    hogs=()
    for _ in $(seq 1 "$(nproc)"); do yes > /dev/null & hogs+=($!); done
    xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' \
      cargo test --locked --features desktop --test desktop_smoke -- --ignored --test-threads=1 --nocapture navigates > "$log" 2>&1
    status=$?
    kill "${hogs[@]}" 2>/dev/null; wait "${hogs[@]}" 2>/dev/null
    ( exit $status )
  else
    xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' \
      cargo test --locked --features desktop --test desktop_smoke -- --ignored --test-threads=1 --nocapture navigates > "$log" 2>&1
  fi
  status=$?
  took=$(awk "BEGIN { printf \"%.1f\", $(date +%s.%N) - $start }")
  if [ $status -eq 0 ]; then
    echo "$i ok ${took}s" >> "$results"
    # The first passing run's snapshots are kept, to compare with a failed one.
    [ "$i" = 1 ] || rm -rf "$watch"
  else
    msg=$(grep -A1 panicked "$log" | tail -1)
    echo "$i FAIL ${took}s $msg" >> "$results"
  fi
  rm -rf /tmp/.tmp* 2>/dev/null
done
echo "$mode: $(grep -c ' ok ' "$results") ok, $(grep -c ' FAIL ' "$results") failed of $runs" >> "$results"
