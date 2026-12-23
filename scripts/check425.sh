#!/bin/sh
# Replay the archived M4.25 evidence. See docs/viewport.md for the source revision.
set -eu
if [ "${1:-}" != summary ]; then
    echo "Usage: sh scripts/check425.sh summary" >&2
    exit 2
fi
sh scripts/check35.sh summary
sh scripts/check4.sh summary
python3 scripts/summary425.py docs/m4.25/evidence
exec python3 scripts/summary425.py docs/m4.25/evidence/reverse
