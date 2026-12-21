#!/bin/sh
# Keep the historical 283-edit driver unchanged, including its assertions.
# Its output name is fixed, so give each run an isolated working directory.
set -eu
root=$PWD
mkdir -p out
dir=${HISTORICAL_DIR:-$(mktemp -d "$root/out/workload3.XXXXXXXX")}
mkdir -p "$dir"
dir=$(realpath "$dir")
export NO_GPU=1
for source in "$@"; do
  app=$(realpath "$source")
  name=$(basename "$app")
  mkdir "$dir/$name"
  (
    cd "$dir/$name"
    node "$root/scripts/bench2.mjs" m2.5 "$app"
  )
  cp "$dir/$name/out/bench2-m2.5/results.json" "$dir/$name.json"
  if [ -z "${first:-}" ]; then
    first=$name
  else
    node scripts/bench2.mjs summary "$dir/$first.json" "$dir/$name.json" >"$dir/$name.md"
  fi
done
echo "Results: $dir"
