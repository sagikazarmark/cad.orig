set ignore-comments := true

[private]
default:
    @just --list

summary:
    sh scripts/check425.sh summary

project-native:
    cargo test --locked --release -p generators -p cad-runtime -p parameters
    scripts/verified.sh cargo test --locked --release -p cad-cli --bin cad
    scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
    python3 scripts/native45.py

project-lint:
    cargo fmt --all --check
    scripts/verified.sh cargo clippy --locked --release -p generators -p cad-cli --all-targets -- -D warnings
    cargo clippy --locked --release --target wasm32-unknown-unknown -p studio -- -D warnings

project-build: project-lint
    sh scripts/ui.sh studio
    sh scripts/worker.sh
    ACTION=clippy sh scripts/worker.sh

project-browser:
    sh scripts/check45.sh smoke

project-firefox:
    env -u VK_DRIVER_FILES -u VK_ICD_FILENAMES xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/firefox45.mjs

project-webkit:
    env -u VK_DRIVER_FILES -u VK_ICD_FILENAMES xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/webkit45.mjs

project-full:
    just project-native
    just project-build
    sh scripts/check45.sh full

project-summary:
    python3 scripts/summary45.py

m5-native:
    cargo test --locked --release -p generators
    scripts/verified.sh cargo test --locked --release -p generators --features kernel

m5-cli:
    scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad

m5-examples:
    mkdir -p out
    python3 scripts/native5.py "$(mktemp -d "$PWD/out/m5-cli.XXXXXXXX")"

m5-browser:
    node scripts/grid5.mjs tour "${DIST:-dist}"

m5-sample:
    node scripts/grid5.mjs sample "${DIST:-dist}"

m5-storage:
    node scripts/storage5.mjs "${DIST:-dist}"

m5-rollback:
    node scripts/grid5.mjs rollback "${DIST:-dist}"

m5-compat:
    python3 scripts/compat5.py

m5-bench:
    node scripts/grid5.mjs bench "${DIST:-dist}"

m5-soak:
    node scripts/grid5.mjs soak "${PROFILE_DIST:?Use a matching allocator build}"

m5-third:
    sh scripts/third5.sh

m5-cross:
    GRID5=1 just project-firefox project-webkit

m5-check:
    sh scripts/check5.sh smoke

m5-full:
    just m5-native project-native project-build
    sh scripts/check5.sh full

m5-summary:
    python3 scripts/summary5.py

m55-native:
    cargo test --locked --release -p generators -p cad-runtime
    just m5-cli
    sh scripts/check55.sh native

m55-browser:
    sh scripts/check55.sh browser

m55-check: m5-cli m55-browser

m55-bench:
    node scripts/prepare55.mjs bench

m55-soak:
    DIST="${PROFILE_DIST:?Use a matching allocator build}" node scripts/prepare55.mjs soak

m55-packing:
    bash scripts/packing55.sh

follow-packing:
    mkdir -p target/packing55
    bash scripts/portfolio.sh

follow-profile:
    sh scripts/profile35.sh "${PROFILE_DIST:?Use a fresh destination}" "${DIST:-dist}"

follow-soak:
    mkdir "${RESULTS:?Choose a new directory}"
    DIST="${PROFILE_DIST:?Use a matching allocator build}" node scripts/prepare55.mjs sequential
    DIST="$PROFILE_DIST" node scripts/prepare55.mjs periodic
    DIST="$PROFILE_DIST" LENGTHS="${RESULTS:?Provide a new folder}/lengths.json" node scripts/prepare55.mjs control
    DIST="$PROFILE_DIST" LENGTHS="$RESULTS/lengths.json" node scripts/prepare55.mjs compaction
    python3 scripts/endurance55.py "$RESULTS"

follow-cross:
    PREPARE55=1 just project-firefox project-webkit

follow-heap:
    mkdir "${RESULTS:?Choose a new directory}"
    DIST="${PROFILE_DIST:?Use a matching allocator build}" node scripts/prepare55.mjs heap

follow-risk:
    mkdir "${RESULTS:?Choose a new directory}"
    node scripts/prepare55.mjs risk
    "${PYTHON:-python3}" scripts/risk55.py "$RESULTS"

follow-bundle:
    "${PYTHON:-python3}" scripts/bundle55.py

follow-artifact:
    python3 scripts/check-bundle55.py

follow-custom:
    python3 scripts/slicers55/custom.py

follow-desktop:
    mkdir "${RESULTS:?Choose a new directory}"
    RESULTS="$RESULTS/gui" just m55-slicers
    RESULTS="$RESULTS/custom" just follow-custom
    python3 scripts/slicers55/summary.py "$RESULTS/gui" "$RESULTS/custom" "$RESULTS/checked"

follow-rack:
    sh scripts/rack55.sh

follow-summary:
    python3 scripts/slicers55/test_check.py
    python3 scripts/summary-follow.py

follow-tests:
    just m55-native follow-packing follow-summary

follow-full:
    : "${RESULTS:?Choose a new directory}" "${M45_DIST:?Use frozen M4.5}"
    mkdir "$RESULTS"
    env -u PROFILE_DIST RESULTS="$RESULTS/full" just m55-full
    just follow-packing follow-cross
    RESULTS="$RESULTS/risk" just follow-risk
    PROFILE_DIST="$RESULTS/full/profile" RESULTS="$RESULTS/endurance" just follow-soak
    PROFILE_DIST="$RESULTS/full/profile" RESULTS="$RESULTS/heap" just follow-heap
    RESULTS="$RESULTS/rack" just follow-rack
    just follow-bundle follow-artifact follow-summary

m55-fixtures:
    sh scripts/check55.sh fixtures

m55-full:
    : "${M5_DIST:?Set M5_DIST to the frozen M5 distribution}"
    just project-native m5-native project-build
    just m55-packing
    sh scripts/check55.sh full
    env -u RESULTS just m5-check project-browser

m55-summary:
    python3 scripts/summary55.py
    python3 scripts/slicers55/test_check.py

m55-slicers-fetch:
    python3 scripts/slicers55/run.py fetch

m55-slicers:
    python3 scripts/slicers55/run.py

legacy-release:
    SLICER_INFO_ONLY=1 sh scripts/check35.sh release

configurator:
    sh scripts/check4.sh full

virtual-display stage:
    xvfb-run -a -s '-screen 0 1600x1100x24' sh scripts/virtual425.sh "{{stage}}"

profile-viewport:
    sh scripts/probe425.sh

viewport-check:
    python3 scripts/graphs2.py > /dev/null
    cargo test --locked --release -p cad-runtime --test geometry
    cargo check --locked --target wasm32-unknown-unknown -p studio
    cargo check --locked --target wasm32-unknown-unknown -p demo --features b
    for backend in webgl webgpu webgpu,webgl; do \
        cargo check --locked --target wasm32-unknown-unknown -p lab --no-default-features --features "$backend" || exit 1; \
    done

viewport-smoke:
    sh scripts/ui.sh auto
    CHROME_ARGS="--enable-unsafe-swiftshader --use-angle=swiftshader" node scripts/test05.mjs --smoke

viewport-workflows:
    actionlint .github/workflows/viewport.yaml

solid-contract:
    cargo test --locked --release -p generators -p cad-runtime -p dioxus-parameters
    cargo check --locked --release --target wasm32-unknown-unknown -p generators

solid-replay dir: m5-cli
    python3 scripts/solid61.py "{{dir}}" replay
    python3 scripts/limits61.py > "{{dir}}/limits.json"

solid-native dir:
    scripts/verified.sh cargo test --locked --release -p generators --features kernel solid_part
    python3 scripts/solid61.py "{{dir}}" native
    scripts/verified.sh cargo run --locked --release -p generators --features kernel --example solid61 -- "{{dir}}" > "{{dir}}/native.json"

solid-worker dir:
    sh scripts/ui.sh studio
    sh scripts/worker.sh
    node scripts/solid61.mjs "{{dir}}"
    node scripts/storage61.mjs "{{dir}}"
    ACTION=clippy sh scripts/worker.sh

solid-readers dir:
    "${PYTHON:-python3}" scripts/verify61.py "{{dir}}" > "{{dir}}/geometry.json"
    python3 scripts/summary61.py "{{dir}}"

solid-summary:
    python3 scripts/summary61.py docs/m6.1/evidence

solid-bundle dir archive:
    python3 scripts/bundle61.py "{{dir}}" "{{archive}}"

solid-artifact archive="Part-Studio-M6.1.zip":
    #!/usr/bin/env bash
    set -eu
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    python3 -m zipfile -e "{{archive}}" "$tmp"
    for file in summary61.py verify61.py verify1.py; do
        cmp "scripts/$file" "$tmp/scripts/$file"
    done
    cd "$tmp"
    sha256sum --quiet -c SHA256SUMS
    python3 scripts/summary61.py evidence
    "${PYTHON:-python3}" scripts/verify61.py . > fresh-check.json
    cmp fresh-check.json evidence/geometry.json

solid-full dir:
    just solid-contract project-lint
    just solid-replay "{{dir}}"
    just solid-native "{{dir}}"
    just solid-worker "{{dir}}"
    just solid-readers "{{dir}}"
    just project-native m5-native m5-examples m55-native follow-packing
    env -u RESULTS just project-browser m5-browser m5-storage m55-browser
    RESULTS="{{dir}}/risk" just follow-risk
    just project-summary m5-summary m55-summary follow-summary solid-summary

editor-state:
    cargo test --locked --release -p generators solid_part
    cargo test --locked --release -p cad-runtime

editor-ui dir:
    node scripts/editor62.mjs "{{dir}}/plate" plate
    node scripts/editor62.mjs "{{dir}}/other" other
    node scripts/editor62.mjs "{{dir}}/wide" wide
    node scripts/editor62.mjs "{{dir}}/narrow" narrow

editor-faults dir:
    node scripts/editor62.mjs "{{dir}}/faults" faults

editor-storage dir:
    node scripts/storage62.mjs "{{dir}}"

editor-firefox dir:
    FIREFOX="${FIREFOX:-$(command -v firefox)}" node scripts/firefox62.mjs "{{dir}}/firefox.json"

editor-readers dir:
    python3 scripts/replay62.py "{{dir}}"
    "${PYTHON:-python3}" scripts/read62.py "{{dir}}"

editor-measure dir long:
    node scripts/measure62.mjs "{{dir}}/bench.json" bench "{{long}}"
    sh scripts/profile35.sh "{{dir}}/profile" "${DIST:-dist}"
    DIST="{{dir}}/profile" node scripts/measure62.mjs "{{dir}}/soak.json" soak
    DIST="{{dir}}/profile" node scripts/measure62.mjs "{{dir}}/history.json" history

editor-full dir:
    just editor-state
    just solid-full "{{dir}}/contract"
    just editor-ui "{{dir}}"
    just editor-faults "{{dir}}"
    just editor-storage "{{dir}}"
    just editor-readers "{{dir}}"
    just editor-measure "{{dir}}" "{{dir}}/contract/designs/long.json"
    just editor-summary "{{dir}}"

editor-bundle dir archive:
    python3 scripts/bundle62.py "{{dir}}" "{{archive}}"

editor-artifact archive="Part-Studio-M6.2.zip":
    #!/usr/bin/env bash
    set -eu
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    python3 -m zipfile -e "{{archive}}" "$tmp"
    for file in read62.py verify1.py summary62.py replay62.py; do
        cmp "scripts/$file" "$tmp/scripts/$file"
    done
    cd "$tmp"
    sha256sum --quiet -c SHA256SUMS
    python3 scripts/summary62.py evidence
    "${PYTHON:-python3}" scripts/read62.py evidence --compare

editor-summary dir="docs/m6.2/evidence":
    python3 scripts/summary62.py "{{dir}}"

studio-contract:
    cargo fmt --all --check
    python3 scripts/graphs2.py > /dev/null
    cargo test --locked --release -p generators -p cad-runtime
    cargo clippy --locked --release --target wasm32-unknown-unknown -p studio -p lab -- -D warnings

studio-build:
    sh scripts/ui.sh studio
    sh scripts/worker.sh
    just m5-cli

studio-adapter dir:
    node scripts/editor62.mjs "{{dir}}/adapter" adapter
    "${PYTHON:-python3}" scripts/adapter.py "{{dir}}/adapter" > "{{dir}}/adapter/geometry.json"

studio-motion dir:
    node scripts/view625.mjs "{{dir}}/visual" "{{dir}}/adapter/thick.json"

studio-summary dir:
    python3 scripts/studio_summary.py "{{dir}}"

studio-snapshots dir:
    SNAPSHOTS=1 just studio-adapter "{{dir}}"
    "${PYTHON:-python3}" scripts/snapshot63.py "{{dir}}/adapter"
    node scripts/measure63.mjs "{{dir}}/poses.json" "{{dir}}/adapter/assembly.json"

studio-profiles dir:
    SLOTS=1 just studio-snapshots "{{dir}}"
    node scripts/editor62.mjs "{{dir}}/profiles" profiles
    "${PYTHON:-python3}" scripts/profiles64.py "{{dir}}/profiles" > "{{dir}}/profiles/geometry.json"
    node scripts/drafts64.mjs "{{dir}}/adapter/slots.json" "{{dir}}/drafts.json"

studio-bundle dir archive:
    "${PYTHON:-python3}" scripts/bundle64.py "{{dir}}" "{{archive}}"

studio-artifact archive="Part-Studio-M6.4.zip":
    #!/usr/bin/env bash
    set -eu
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    python3 -m zipfile -e "{{archive}}" "$tmp"
    for file in adapter.py read62.py snapshot63.py profiles64.py offline64.py studio_summary.py verify1.py; do
        cmp "scripts/$file" "$tmp/scripts/$file"
    done
    "${PYTHON:-python3}" -B scripts/offline64.py "$tmp" --geometry

# Private M6.45. Use empty, separate directories for each experiment.
studio-rack dir:
    #!/usr/bin/env bash
    set -eu
    for task in holes vesa case hex carrier ear rail; do
        path="{{dir}}/final/$task"
        TOUR=1 node scripts/editor62.mjs "$path" rack "$task"
        "${PYTHON:-python3}" scripts/read645.py "$path" "$task" > "$path/validation.json"
    done

studio-journey dir:
    TABLE=1 just studio-adapter "{{dir}}/round"
    TABLE=1 just studio-profiles "{{dir}}/rerun"
    TOUR=1 TABLE=1 SLOTS=1 SNAPSHOTS=1 CONTEXT=1 just studio-adapter "{{dir}}/context"
    "${PYTHON:-python3}" scripts/read645.py "{{dir}}/context/adapter" nuc > "{{dir}}/context/adapter/validation.json"
    node scripts/context645.mjs "{{dir}}/context-check.json" "{{dir}}/rerun/adapter/attached.json"
    node scripts/conflict645.mjs "{{dir}}/conflict.json" "{{dir}}/context/adapter/assembly.json"

studio-inspect dir:
    SOFTWARE=1 node scripts/recovery645.mjs "{{dir}}/recovery.json"
    SHADOW=1 node scripts/retina645.mjs "{{dir}}/stress/gl" "{{dir}}/context/adapter/slots.json"
    SOFTWARE=1 WEBGPU=1 SHADOW=1 node scripts/retina645.mjs "{{dir}}/stress/gpu" "{{dir}}/context/adapter/slots.json"
    GESTURES=1 node scripts/view625.mjs "{{dir}}/after/gl" "{{dir}}/round/adapter/thick.json"
    SOFTWARE=1 WEBGPU=1 GESTURES=1 node scripts/view625.mjs "{{dir}}/after/gpu" "{{dir}}/round/adapter/thick.json"

studio-cycles dir:
    sh scripts/profile35.sh "{{dir}}/counted" "${DIST:-dist}"
    DIST="{{dir}}/counted" node scripts/cycles645.mjs "{{dir}}/retained-preview.json" preview
    DIST="{{dir}}/counted" node scripts/cycles645.mjs "{{dir}}/retained-assembly.json" assembly "{{dir}}/final/rail/shared.json"
    DIST="{{dir}}/counted" CYCLES=1500 node scripts/cycles645.mjs "{{dir}}/extended-preview.json" preview
    DIST="{{dir}}/counted" CYCLES=1500 node scripts/cycles645.mjs "{{dir}}/extended-assembly.json" assembly "{{dir}}/final/rail/shared.json"

studio-pack645 dir archive:
    "${PYTHON:-python3}" -B scripts/bundle645.py "{{dir}}" "{{archive}}"

studio-check645 archive="Part-Studio-M6.45.zip":
    #!/usr/bin/env bash
    set -eu
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    python3 -m zipfile -e "{{archive}}" "$tmp"
    for script in offline645.py adapter.py verify1.py read62.py snapshot63.py profiles64.py read645.py summary61.py; do
        cmp scripts/"$script" "$tmp/scripts/$script"
    done
    "${PYTHON:-python3}" -B scripts/offline645.py "$tmp" --geometry
