#!/usr/bin/env bash
# Runs the tasks listed in .github/agent4/tasks and publishes logs and screenshots as a git blob.
set -u
out="$RUNNER_TEMP/agent4"
mkdir -p "$out/shots"
summary="$out/summary.txt"
: > "$summary"
run_task() {
  local name="$1"; shift
  local start=$SECONDS
  if "$@" > "$out/$name.log" 2>&1 < /dev/null; then status=ok; else status=FAIL; fi
  echo "$name $status $((SECONDS - start))s" | tee -a "$summary"
}
while read -r task args; do
  case "$task" in
    ''|'#'*) ;;
    fmt) run_task fmt cargo fmt --all -- --check ;;
    fmtdiff) run_task fmtdiff bash -c 'cargo fmt --all && git diff' ;;
    clippy) run_task clippy cargo clippy --locked --all-targets -- -D warnings ;;
    check) run_task check cargo check --locked --all-targets ;;
    test) run_task test cargo test --locked $args ;;
    nodesk) run_task nodesk cargo test --locked --no-default-features $args ;;
    smoke) . .github/agent4/cef-env.sh; run_task smoke xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' cargo test --locked --test desktop_smoke -- --ignored --test-threads=1 --nocapture $args ;;
    smokeshots) . .github/agent4/cef-env.sh; run_task smoke xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' bash -c 'for i in $(seq 1 40); do import -window root "$0/shots/s-$i.png" 2>/dev/null; sleep 0.4; done & cargo test --locked --test desktop_smoke -- --ignored --test-threads=1 --nocapture navigates' "$out" ;;
    smoke2) . .github/agent4/cef-env.sh; run_task "smoke-$args" xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' cargo test --locked --test desktop_smoke -- --ignored --test-threads=1 --nocapture navigates ;;
    usemain) run_task usemain bash -c 'git fetch -q origin main && git checkout FETCH_HEAD -- src assets tests Cargo.toml Cargo.lock && cargo build --locked 2>&1 | tail -2' ;;
    loop) . .github/agent4/cef-env.sh; run_task "loop-${args// /-}" bash .github/agent4/loop.sh "$out/loop" $args ;;
    ws) . .github/agent4/cef-env.sh; run_task "ws-${args// /-}" xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' python3 .github/agent4/workspace_remove.py "$out/ws" $args ;;
    startup) . .github/agent4/cef-env.sh; run_task "startup-${args%% *}" xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' python3 .github/agent4/startup.py "$out/startup.txt" $args ;;
    wstrace) . .github/agent4/cef-env.sh; run_task "wstrace-${args// /-}" env SCTERRA_BIN=target/debug/scterra-trace xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' python3 .github/agent4/workspace_remove.py "$out/wstrace" $args ;;
    variant) run_task "variant-$args" bash .github/agent4/variant.sh "$args" ;;
    shots) run_task shots xvfb-run -a -s '-screen 0 1280x860x24 -nolisten tcp' bash .github/agent4/shots.sh "$out/shots" .github/agent4/$args ;;
    *) echo "unknown task $task" >> "$summary" ;;
  esac
done < .github/agent4/tasks
cd "$RUNNER_TEMP" && tar czf agent4.tgz agent4
python3 - <<'PY'
import base64, json, os, urllib.request
data = open(os.path.join(os.environ["RUNNER_TEMP"], "agent4.tgz"), "rb").read()
body = json.dumps({"content": base64.b64encode(data).decode(), "encoding": "base64"}).encode()
req = urllib.request.Request(
    f"https://api.github.com/repos/{os.environ['GITHUB_REPOSITORY']}/git/blobs",
    data=body,
    headers={"Authorization": "Bearer " + os.environ["GH_TOKEN"], "Accept": "application/vnd.github+json"},
)
sha = json.load(urllib.request.urlopen(req))["sha"]
summary = open(os.path.join(os.environ["RUNNER_TEMP"], "agent4", "summary.txt")).read().replace("\n", " | ")
print(f"::notice title=agent4-results::{sha} {summary}")
PY
