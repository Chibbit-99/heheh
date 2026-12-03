#!/bin/sh
# Regenerates the Lucide icon table and the compiled stylesheets for the Rust pages.
# Needs Node 22. Run from anywhere: sh assets/ui/build.sh
set -e
cd "$(dirname "$0")"
tools="${SCTERRA_UI_TOOLS:-$PWD/.tools}"
if [ ! -x "$tools/node_modules/.bin/tailwindcss" ]; then
  mkdir -p "$tools"
  (cd "$tools" && npm init -y >/dev/null && npm install --no-audit --no-fund tailwindcss@4.3.3 @tailwindcss/cli@4.3.3 lucide-static@1.64.0 >/dev/null)
fi
node icons.mjs "$tools/node_modules/lucide-static/icons" ../../src/web_ui/icons.rs ../../src/web_ui ../../src/internal_pages ../../src/desktop
# Tailwind looks for its own package beside the input file.
linked=""
if [ ! -e node_modules ]; then
  ln -s "$tools/node_modules" node_modules
  linked=1
fi
trap '[ -n "$linked" ] && rm -f node_modules' EXIT
"$tools/node_modules/.bin/tailwindcss" --input internal.css --output internal.generated.css --minify
