#!/bin/sh
set -eu
mkdir -p out
dir=$(mktemp -d out/m9-solver.XXXXXXXX)
echo "Solver evidence: $dir"
rustc -Vv
node --version
build() {
    name=$1
    shift
    set -- --edition=2021 -C opt-level=3 -C codegen-units=1 -C panic=abort \
        -C strip=symbols "$@" experiments/m9/solver/probe.rs
    if [ -n "${CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER:-}" ]; then
        rustc "$@" -C "linker=$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER" -o "$dir/$name"
    else
        rustc "$@" -o "$dir/$name"
    fi
    rustc "$@" --target wasm32-unknown-unknown --crate-type cdylib -o "$dir/$name.wasm"
}
build propagation
build elimination --cfg elimination
node experiments/m9/solver/check.mjs "$dir" > "$dir/results.jsonl"
cat "$dir/results.jsonl"
