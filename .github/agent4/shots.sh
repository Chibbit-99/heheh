#!/usr/bin/env bash
# Drives the Rust browser under Xvfb from a step file and takes screenshots.
# Steps: launch [args] | go <url> | key <keys> | type <text> | click <x> <y> | rclick <x> <y> | sleep <s> | shot <name> | quit | sh <cmd>
set -u
out="$1"; steps="$2"
mkdir -p "$out"
cargo build --locked 2>&1 | tail -3
bin="$PWD/target/debug/scterra"
# The CEF runtime, wherever the workflow unpacked it.
cefdir="$(dirname "$(find "${CEF_PATH:-$RUNNER_TEMP}" "$PWD/target/debug" -name libcef.so -print -quit 2>/dev/null)")"
export LD_LIBRARY_PATH="$cefdir${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
echo "CEF from $cefdir"
if [ ! -f "$PWD/target/debug/resources.pak" ]; then
  resdir="$(dirname "$(find "${CEF_PATH:-$RUNNER_TEMP}" -name resources.pak -print -quit)")"
  cp -rn "$cefdir"/. "$PWD/target/debug/" && cp -rn "$resdir"/. "$PWD/target/debug/"
  echo "copied CEF runtime from $cefdir and $resdir"
fi
profile="$(mktemp -d)"
export PROFILE="$profile"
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
    sleep) sleep "$1" ;;
    shot) import -window root "$out/$1.png" ;;
    sh) bash -c "$*" ;;
    quit) [ -n "$pid" ] && kill "$pid" 2>/dev/null; sleep 1 ;;
  esac
done < "$steps"
[ -n "$pid" ] && kill "$pid" 2>/dev/null
cp "$profile/profile.json" "$out/profile.json" 2>/dev/null
exit 0
