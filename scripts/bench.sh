#!/bin/sh
# Run from the repository root. Builds and serves only on ephemeral loopback.
set -eu
if [ -z "${CHROME:-}" ]; then
  for browser in chromium chromium-browser google-chrome "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"; do
    if command -v "$browser" >/dev/null 2>&1; then
      CHROME=$(command -v "$browser")
      export CHROME
      break
    fi
  done
fi
npm ci
sh scripts/ui.sh a shell webgpu webgl auto
sh scripts/worker.sh
status=0
node scripts/bench.mjs || status=$?
out=${RESULTS:-out/bench05}
python3 scripts/summary05.py "$out/results.json" >"$out/summary.md"
cat "$out/summary.md"
exit "$status"
