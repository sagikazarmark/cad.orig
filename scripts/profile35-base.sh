#!/bin/sh
# Apply only diagnostic instrumentation to a disposable M3 source archive.
set -eu
dest=$(realpath -m "${1:?profile destination}")
release=$(realpath "${2:?matching M3 release directory}")
mkdir -p out
work=$(mktemp -d "$PWD/out/profile35.XXXXXXXX")
git archive 973d7608325a55e2a2b87afb2b01a58aca849523 | tar -xf - -C "$work"
git show ec73ab67600ce0512d3857f13c5cbd013ab6f019:scripts/profile35.sh > "$work/scripts/profile35.sh"
cp crates/cad-workspace/src/memory.rs "$work/crates/studio/src/"
export CARGO_TARGET_DIR=$(realpath -m "${CARGO_TARGET_DIR:-target}")
cd "$work"
cat >>crates/studio/Cargo.toml <<'EOF'

[features]
profile-memory=[]
profile-stacks=["profile-memory"]
EOF
sed -i '1i #[cfg(feature = "profile-memory")] mod memory;' crates/studio/src/main.rs
python3 - <<'PY'
from pathlib import Path
path = Path("crates/studio/src/assembly.rs")
source = path.read_text()
marker = '            div {class:"flex gap-2",\n                Button {size:ButtonSize::Sm, disabled:blocked || state.undo'
assert source.count(marker) == 1
source = source.replace(marker, '''            div {class:"flex gap-2",
                "data-undo":state.undo.len().to_string(),
                "data-redo":state.redo.len().to_string(),
                "data-source":state.undo.iter().chain(&state.redo).map(|(d,_)| {
                    d.parameters["definitions"].as_array().unwrap().iter().filter_map(|def|
                        def["component"]["parameters"]["step"].as_str()).map(str::len).sum::<usize>()
                }).sum::<usize>().to_string(),
                Button {size:ButtonSize::Sm, disabled:blocked || state.undo''')
path.write_text(source)
PY
find crates -name '*.rs' -exec touch {} +
sh scripts/profile35.sh "$dest" "$release"
