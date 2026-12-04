#!/usr/bin/env bash
# Drives the Rust browser under Xvfb from a step file and takes screenshots.
# Steps: launch [args] | go <url> | key <keys> | type <text> | click/rclick/mclick/dblclick <x> <y> | wheel <x> <y> <button> <times> | drag <x1> <y1> <x2> <y2> | sleep <s> | shot <name> | quit | sh <cmd>
set -u
out="$1"; steps="$2"
mkdir -p "$out"
bin="$PWD/target/debug/scterra"
. .github/agent4/cef-env.sh
profile="$(mktemp -d)"
export PROFILE="$profile" out
pid=""
win() { xdotool search --onlyvisible --name 'scTerra' 2>/dev/null | head -1; }
while IFS= read -r line; do
  set -- $line
  cmd="${1:-}"; shift || true
  case "$cmd" in
    ''|'#'*) ;;
    launch)
      SCTERRA_DATA_DIR="$profile" XDG_CACHE_HOME="$profile/cache" "$bin" --disable-gpu --disable-background-networking --no-sandbox "$@" > "$out/browser.log" 2>&1 &
      pid=$!
      for i in $(seq 1 100); do [ -n "$(win)" ] && break; sleep 0.2; done
      w=$(win); xdotool windowsize "$w" 1280 860 windowmove "$w" 0 0 windowfocus "$w" 2>/dev/null; sleep 2 ;;
    go) xdotool key --delay 60 ctrl+l; sleep 0.3; xdotool type --delay 10 --clearmodifiers "$*"; xdotool key Return; sleep 2 ;;
    key) xdotool key --delay 80 "$@"; sleep 0.5 ;;
    type) xdotool type --delay 15 --clearmodifiers "$*"; sleep 0.5 ;;
    click) xdotool mousemove "$1" "$2" click 1; sleep 0.8 ;;
    rclick) xdotool mousemove "$1" "$2" click 3; sleep 0.8 ;;
    move) xdotool mousemove "$1" "$2"; sleep 0.8 ;;
    mclick) xdotool mousemove "$1" "$2" click 2; sleep 0.8 ;;
    dblclick) xdotool mousemove "$1" "$2" click --repeat 2 --delay 80 1; sleep 0.8 ;;
    wheel) xdotool mousemove "$1" "$2" click --repeat "$4" --delay 60 "$3"; sleep 0.8 ;;
    drag)
      xdotool mousemove "$1" "$2" mousedown 1; sleep 0.3
      for i in 1 2 3 4 5 6 7 8 9 10; do
        xdotool mousemove $(( $1 + ($3 - $1) * i / 10 )) $(( $2 + ($4 - $2) * i / 10 )); sleep 0.08
      done
      sleep 0.3; xdotool mouseup 1; sleep 1 ;;
    sleep) sleep "$1" ;;
    shot) import -window root "$out/$1.png" ;;
    sh) bash -c "$*" ;;
    quit) [ -n "$pid" ] && kill "$pid" 2>/dev/null; sleep 1 ;;
  esac
done < "$steps"
[ -n "$pid" ] && kill "$pid" 2>/dev/null
cp "$profile/profile.json" "$out/profile.json" 2>/dev/null
exit 0
