#!/usr/bin/env bash
# Private M1-15 probe. Reuse trusted 0091218 release deps, not a release recipe.
set -euo pipefail
export LC_ALL=C CARGO_NET_OFFLINE=true
root=$PWD
base=$(realpath "${1:?pass the isolated 0091218 target directory}")
cache=$(realpath "${OCCT_CACHE:-target/occt-cache}")
supplier=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/cadrum-0.9.3)
test "${#supplier[@]}" = 1
mkdir -p out/m1-dist
run=$(mktemp -d "$root/out/m1-dist/run.XXXXXXXX")
git archive 0091218 Cargo.lock crates/cad-cli/src/main.rs crates/cad-worker/src/lib.rs \
    scripts/{browser05.mjs,occt.sh,occt.sha256,verified.sh,worker.sh} | tar -xf - -C "$run"
cp scripts/m1-relink.mjs "$run/scripts/"
cp -r "${supplier[0]}"/{build.rs,patches} "$run/"
cd "$run"
export TMPDIR="$PWD/tmp" OCCT_CACHE="$PWD/input"
mkdir tmp input deps
rustc -V
g++ --version | head -1
wasm-bindgen --version
sha256sum Cargo.lock scripts/occt.sha256
sha256sum -c <<'HASHES'
4b3ecaa559cd4f772a8a763668ca692bf79a36b05c41e8871139eb8d4625de9c  ../V8_0_2.tar.gz
2a728ee39dd9cf468151365beafefc27b00c4242a9c7d65bd52d599a95a38051  build.rs
45ea8d7db8ab9b4842d74f3e5c3a488e4893377a5fcf34c238f01f4a8a5340a2  patches/pr1.patch
3e0f9751792b25685e65df1030c5392dd812a8a576583d9878270fc288a2588e  patches/pr2.patch
d8ba55a3ad9177dfcc28db94537d134963c647253b38af4c3f43de017c1e9b38  patches/pr3.patch
HASHES

# Copy first. Only the scratch cache is ever passed to the wrappers.
while read -r _ file; do cp "$cache/$file" input/; done < scripts/occt.sha256
(cd input && sha256sum -c ../scripts/occt.sha256)
sh scripts/verified.sh sh -ec 'cp -r "$OCCT_ROOT" native'
sh -ec '. ./scripts/occt.sh
    provision_occt wasm32-unknown-unknown
    cp -r "$OCCT_ROOT" wasm'
reject() {
    local file="input/occt-8_0_2_rev0-$1.tar.xz"
    shift
    printf 'broken\n' > "$file"
    if "$@" > negative.log 2>&1; then exit 1; fi
    grep -F "SHA-256 mismatch for ${file#input/}" negative.log
    test ! -e payload
}
reject x86_64_unknown_linux_gnu sh scripts/verified.sh touch payload
ENGINE=false reject wasm32_unknown_unknown sh scripts/worker.sh

# Rust 1.100 host layout. Keep the original cadrum out of transitive search.
find "$base/release/build" -type f \( -name '*.rlib' -o -name '*.so' \) \
    ! -name 'libcadrum-*.rlib' -exec ln -st deps {} +
cp "$base"/release/build/cadrum/*/out/libcadrum-*.rlib deps/libcadrum.rlib
worker="$base/worker/target"
cp "$worker"/wasm32-unknown-unknown/release/deps/libcadrum-*.rlib wasm/libcadrum.rlib
sha256sum deps/libcadrum.rlib wasm/libcadrum.rlib

# Use just the hash-checked supplier's patch functions, without CMake or pruning.
tar -xzf ../V8_0_2.tar.gz
{
    echo 'use std::path::{Path, PathBuf}; fn main() { let source_dir = PathBuf::from("OCCT-8_0_2");'
    sed -n '334,339p;430,434p;442,$p' build.rs |
        sed 's/source_dir.join(path)/Path::new("replay").join(path)/'
} > replay.rs
rustc --edition 2024 -L dependency=deps --extern walkdir="$(echo deps/libwalkdir-*.rlib)" \
    replay.rs -o replay-patches
./replay-patches
python3 -I - <<'PY'
from pathlib import Path
from subprocess import check_output
import hashlib, re

def files(root):
    return {p.relative_to(root): re.sub(rb"^// Stubbed by cadrum build.rs at unix=\d+",
            b"// Stubbed by cadrum build.rs at unix=0", p.read_bytes())
            for p in Path(root).rglob("*") if p.is_file()}

def members(path):
    return check_output(["ar", "p", path])

patched = files("replay")
assert len(patched) == 26
print("normalized replay", hashlib.sha256(b"".join(patched[k] for k in sorted(patched))).hexdigest())
source = Path("OCCT-8_0_2")
headers = {(p.name, hashlib.sha256(p.read_bytes()).digest())
           for p in (source / "src").rglob("*") if p.is_file()}
version = (source / "adm/templates/Standard_Version.hxx.in").read_bytes()
for key, value in [(b"OCCT_VERSION_DATE", b"2026-12-02"), (b"OCC_VERSION_MAJOR", b"8"),
                   (b"OCC_VERSION_MINOR", b"0"), (b"OCC_VERSION_MAINTENANCE", b"2"),
                   (b"SET_OCC_VERSION_DEVELOPMENT", b"")]:
    version = version.replace(b"@" + key + b"@", value)
for name, archive in [("native", "deps/libcadrum.rlib"), ("wasm", "wasm/libcadrum.rlib")]:
    root = Path(name)
    assert files(root / "OCCT-8_0_2") == patched
    installed = {p.name: p for p in (root / "include/opencascade").iterdir() if p.is_file()}
    assert installed.pop("Standard_Version.hxx").read_bytes() == version
    assert len(installed) == 7133
    for filename, path in installed.items():
        assert (filename, hashlib.sha256(path.read_bytes()).digest()) in headers, path
    for doc in ["LICENSE_LGPL_21.txt", "OCCT_LGPL_EXCEPTION.txt"]:
        assert (root / "share/doc/opencascade" / doc).read_bytes() == (source / doc).read_bytes()
    data = members(archive)
    libs = list((root / "lib").glob("libTK*.a"))
    assert len(libs) == 19
    for lib in libs:
        payload = members(lib)
        assert payload and payload in data, lib
    print(name, "26 changed files, 7133 headers + version template, 2 licenses, 19 OCCT ar payloads matched")
PY

unit=APIHeaderSection_MakeHeader.cxx
src=OCCT-8_0_2/src/DataExchange/TKDESTEP/APIHeaderSection/$unit
sha256sum "$src"
sed '1i// M1 private test, 2026-12-20: mark STEP file descriptions.
     s/"Open CASCADE Model"/"M1 RELINKED Kernel"/' "$src" > "$unit"
g++ -std=c++17 -DNDEBUG -O2 -fPIC -Inative/include/opencascade -c "$unit" -o "$unit.o"
vendor_image=$(sed -n 's/^image=//p' scripts/worker.sh)
for mode in original changed; do
    if [[ $mode == changed ]]; then ar rs deps/libcadrum.rlib "$unit.o"; fi
    args=()
    for dep in anyhow clap model serde_json; do
        files=(deps/lib"$dep"-*.rlib)
        test "${#files[@]}" = 1
        args+=(--extern "$dep=${files[0]}")
    done
    rustc --edition 2024 --crate-name cad_cli -O crates/cad-cli/src/main.rs \
        -L dependency=deps --extern cadrum=deps/libcadrum.rlib "${args[@]}" -o "$mode-cli"
    "./$mode-cli" generate --model nuc7 --out "$mode" > "$mode.json"
    # shellcheck disable=SC2016
    "${ENGINE:-podman}" run --rm --pull=never --network=none \
        -v "$worker:/target:ro" -v "$PWD:/probe" -w /probe "$vendor_image" sh -ec '
        export CARGO_PKG_NAME=cad-worker CARGO_MANIFEST_DIR=/probe/crates/cad-worker CARGO_PKG_VERSION=0.1.0
        d=/target/wasm32-unknown-unknown/release/deps
        lib=$SYSROOT/lib/wasm32-wasip1
        if [ "$1" = changed ]; then
            rustc -V
            clang++ --version | head -1
            clang++ $CXXFLAGS_wasm32_unknown_unknown -mllvm -wasm-use-legacy-eh=true \
                -std=c++17 -DNDEBUG -O2 -Iwasm/include/opencascade -c "$2" -o "$2.obj"
            /opt/wasi-sdk/bin/llvm-ar rs wasm/libcadrum.rlib "$2.obj"
        fi
        rustc --edition 2024 --crate-name cad_worker --crate-type cdylib --target wasm32-unknown-unknown \
            -O crates/cad-worker/src/lib.rs -L dependency=$d -L dependency=/target/release/deps \
            --extern cadrum=wasm/libcadrum.rlib --extern model="$(echo "$d"/libmodel-*.rlib)" \
            --extern wasm_bindgen="$(echo "$d"/libwasm_bindgen-*.rlib)" \
            -L native="$lib/eh" -L native="$lib" -l static=c++abi -l static=unwind -l static=c \
            -o "$1.wasm"' sh "$mode" "$unit"
    wasm-bindgen --target web --out-dir "dist/$mode" --out-name worker "$mode.wasm"
    sha256sum "$mode-cli" "$mode/gauge.step" "dist/$mode"/worker{.js,_bg.wasm}
done
node scripts/m1-relink.mjs
