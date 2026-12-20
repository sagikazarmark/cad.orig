#!/bin/sh
set -eu
if [ "$#" -eq 0 ]; then
    echo "Usage: scripts/verified.sh cargo build --locked -p cad-cli ..." >&2
    exit 2
fi
. ./scripts/occt.sh
provision_occt "$(rustc -vV | sed -n 's/^host: //p')"
"$@"
