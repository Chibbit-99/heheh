#!/usr/bin/env bash
# Builds another version of the browser next to the current one, as target/debug/scterra-<name>,
# then puts the current sources back and rebuilds them.
#   nogate: the merged code, but the first pages don't wait for the sites rail.
#   trace:  the merged code with TRACE lines on stderr along the sidebar's right-click path.
#   pre33:  main before PR #33 (155de85), whose sites rail was native buttons.
set -euo pipefail
name="$1"
case "$name" in
  nogate)
    sed -i 's/if active_chrome(&state).is_some_and(|chrome| chrome.sidebar_sites.has_rail()) {/if false \&\& active_chrome(\&state).is_some_and(|chrome| chrome.sidebar_sites.has_rail()) {/' src/desktop/mod.rs
    grep -c 'if false && active_chrome' src/desktop/mod.rs
    ;;
  trace)
    python3 .github/agent4/trace.py
    ;;
  pre33)
    git fetch -q --depth 1 origin 155de853a4786b5b47029a406f2f15dbe97d716d
    git checkout FETCH_HEAD -- src assets Cargo.toml Cargo.lock
    ;;
esac
cargo build --locked 2>&1 | tail -2
cp target/debug/scterra "target/debug/scterra-$name"
git checkout HEAD -- src assets Cargo.toml Cargo.lock
cargo build --locked 2>&1 | tail -2
