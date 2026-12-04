# Sourced: puts the CEF runtime where the debug binary finds it.
cargo build --locked 2>&1 | tail -3
# The CEF runtime, wherever the workflow unpacked it.
cefdir="$(dirname "$(find "${CEF_PATH:-$RUNNER_TEMP}" "$PWD/target/debug" -name libcef.so -print -quit 2>/dev/null)")"
export LD_LIBRARY_PATH="$cefdir${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
echo "CEF from $cefdir"
if [ ! -f "$PWD/target/debug/resources.pak" ]; then
  resdir="$(dirname "$(find "${CEF_PATH:-$RUNNER_TEMP}" -name resources.pak -print -quit)")"
  cp -rn "$cefdir"/. "$PWD/target/debug/" && cp -rn "$resdir"/. "$PWD/target/debug/"
  echo "copied CEF runtime from $cefdir and $resdir"
fi
