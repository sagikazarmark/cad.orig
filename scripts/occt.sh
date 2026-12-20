# Sourced from verified.sh and worker.sh, with set -eu, from the project root.
# Cache compressed bytes only. Each invocation gets its own fresh verified tree.
provision_occt() {
    release=occt-8_0_2_rev0
    name=$release-$(printf '%s' "$1" | tr - _)
    file=$name.tar.xz
    expected=$(awk -v file="$file" '$2 == file { print $1 }' scripts/occt.sha256)
    if [ -z "$expected" ]; then
        echo "No pinned OCCT archive for $1" >&2
        exit 1
    fi

    cache=${OCCT_CACHE:-target/occt-cache}
    mkdir -p "$cache" target
    stage=$(mktemp -d "$PWD/target/verified.XXXXXXXX")
    trap 'rm -rf "$stage"' EXIT
    trap 'exit 1' HUP INT TERM
    if [ -f "$cache/$file" ]; then
        cp "$cache/$file" "$stage/$file"
    elif [ "${CARGO_NET_OFFLINE:-false}" = true ]; then
        echo "Offline: missing $cache/$file" >&2
        exit 1
    else
        curl -q --proto '=https' -fsSL --retry 2 -o "$stage/$file" \
            "https://github.com/lzpel/cadrum/releases/download/$release/$file"
    fi

    if command -v sha256sum >/dev/null; then
        digest=$(sha256sum < "$stage/$file")
    else
        digest=$(shasum -a 256 < "$stage/$file")
    fi
    if [ "${digest%% *}" != "$expected" ]; then
        echo "SHA-256 mismatch for $file: expected $expected, got ${digest%% *}" >&2
        exit 1
    fi
    echo "Verified $file SHA-256 $expected" >&2
    if [ ! -f "$cache/$file" ]; then
        cp "$stage/$file" "$cache/.$file.$$"
        mv "$cache/.$file.$$" "$cache/$file"
    fi
    tar -xJf "$stage/$file" -C "$stage"
    export OCCT_ROOT="$stage/$name"
    test -f "$OCCT_ROOT/$name"
    # cadrum will try to download even with OCCT_ROOT if its cache check fails.
    export CADRUM_PREBUILT_URL=file:///dev/null CADRUM_SOURCE_URL=file:///dev/null
}
