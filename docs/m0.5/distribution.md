# M0.5-10 · Verified builds and distribution review

**Keep this experiment private.** We can rebuild the CLI and browser worker
against pinned OCCT binaries on Linux. We have no release-ready source and
relink package. The [build evidence](evidence/distribution.txt) includes
negative tests, runtime hashes and the limits of the checks.

## Reproduce from the repository root

Use `devenv shell` with the checked-in lock, or install the
[M0 prerequisites](../../README.md) directly. The verification scripts use
POSIX sh, curl, tar with xz support, awk, mktemp and `sha256sum` (or
`shasum -a 256`). Keep a working Docker or rootless Podman installation
on the host. A native-only build needs no engine.

```sh
scripts/verified.sh cargo build --release --locked -p cad-cli
scripts/verified.sh cargo test --release --locked -p model --lib
target/release/cad-cli generate --model nuc7 --gap-mm 0.30 --out out/verified7
ENGINE=podman sh scripts/worker.sh    # omit ENGINE for Docker
```

Use the same wrapper for any native command that builds `model`, including
`cargo run`, `test`, `clippy` and the live `native` demo. The UI builds
without OCCT. Plain Cargo remains available for M0 compatibility; **it
bypasses verification**. Cargo's lock and offline mode alone do not control
cadrum's own HTTP client. For a clean check use a fresh checkout with no
compiled target cache. Only reuse trusted Cargo registries and build outputs.

* [Hashes](../../scripts/occt.sha256) are checked into Git. Compare with
  [release metadata](https://api.github.com/repos/lzpel/cadrum/releases/tags/occt-8_0_2_rev0)
  during review. The supplier release is mutable; these pins protect against
  later changes, with no independent signature or binary provenance proof.
  Linux GNU and Darwin x86-64/arm64 plus `wasm32-unknown-unknown` passed
  archive checks. Only Linux x86-64 and the worker were compiled here.
  The native wrapper selects `rustc`'s host. Other hosts, cross-compilation
  and Windows are outside this workflow.
* [Provisioning](../../scripts/occt.sh) copies the cached archive or downloads
  over HTTPS into a private directory. It verifies those bytes **before**
  extraction on every invocation, including cache hits. On mismatch delete
  the named corrupt file after investigation; the script never accepts a
  replacement hash from the network. A fresh extraction avoids trusting
  stale files or a marker. Its absolute `OCCT_ROOT` lasts through the command;
  the [worker](../../scripts/worker.sh) mounts it read-only at `/occt`.
  Both cadrum fallback URLs point to `file:///dev/null` so a cache miss
  cannot silently switch to an unverified download. Fresh native paths can
  trigger recompilation: run the built binary directly for repeated jobs.
* `OCCT_CACHE` defaults to `target/occt-cache`. Set an absolute location
  outside `target` to retain archives across cleans. To provision offline,
  transfer the exact `.tar.xz` files named in the manifest, prefetch the
  locked dependencies for the host and separately for the worker
  (`target/worker/cargo`), and preload the digest-pinned image. A first
  online build warms these caches. Set `CARGO_NET_OFFLINE=true` on the
  above commands to require cached archives; the worker also passes
  `--pull=never --network=none`. `ACTION=clippy` needs network access to add
  Clippy in the disposable image. Rootful Docker can create root-owned
  files under `target/worker`.

### Nix and SDK boundary

[devenv](../../devenv.nix) now reads the host Rust version, components and
WASM target from `rust-toolchain.toml` via locked `rust-overlay`. Previously
the default selected Rust 1.99.1. The shell supplies the matching
`wasm-bindgen-cli` 0.2.130, Node 24, npm, Python 3.13, C/C++ and archive
tools. The container engine, browser, GPU drivers, WebKit/GTK libraries and
optional verification wheels remain host prerequisites for their respective
experiments. Neither the shell nor this workflow guarantees bit-for-bit
reproduction across machines.

Keep the pinned Linux amd64 worker image. Its stable Rust 1.97.0 builds for
`wasm32-unknown-unknown`; the C++ bridge uses WASI SDK 33 Clang 22.1.0,
`wasm32-wasip1`, C++ exceptions and the rebuilt legacy EH sysroot.
[Stock SDK 33](https://github.com/WebAssembly/wasi-sdk/blob/c10c0507deb3e5aad506f1f9f32084e49a21834b/cmake/wasi-sdk-sysroot.cmake#L279)
sets `-wasm-use-legacy-eh=false`; [cadrum's recipe](https://github.com/lzpel/cadrum/blob/1a6166bf3946f6befd3e052c4acc8c89d64c1f5b/docker/Dockerfile_wasm32-unknown-unknown)
changes it to `true`, matching the wrapper in `build.rs`. The pinned
[nixpkgs wasilibc](https://github.com/NixOS/nixpkgs/blob/5845f98838c97f955775009bea141c8e442b692c/pkgs/by-name/wa/wasilibc/package.nix)
is version 32 and supplies no equivalent C++ EH build. A container-free
Nix worker would need a separate pinned sysroot derivation with this patch,
matching runtime archives, flags and a browser exception/STEP smoke test.
That path remains untested. ARM hosts may need amd64 emulation.

## What goes into the binaries

1. Cargo locks [cadrum 0.9.3](https://docs.rs/crate/cadrum/0.9.3/source/)
   (MIT). Its packaged `build.rs` and three patches match the
   [prebuilt release commit](https://github.com/lzpel/cadrum/tree/1a6166bf3946f6befd3e052c4acc8c89d64c1f5b)
   by SHA-256. The [makefile](https://github.com/lzpel/cadrum/blob/1a6166bf3946f6befd3e052c4acc8c89d64c1f5b/makefile#L29-L34)
   uses `CADRUM_BUNDLE_RUNTIME=1` with `--features source`.
   The [Linux recipe](https://github.com/lzpel/cadrum/blob/1a6166bf3946f6befd3e052c4acc8c89d64c1f5b/docker/Dockerfile_x86_64-unknown-linux-gnu)
   targets manylinux 2.28 with system GCC 8.5. Base tags, package installs
   and rustup `stable` can drift. These recipes alone cannot reconstruct
   the original build environment.
2. The [source build](https://github.com/lzpel/cadrum/blob/1a6166bf3946f6befd3e052c4acc8c89d64c1f5b/build.rs#L322-L435)
   starts from [OCCT V8_0_2](https://github.com/Open-Cascade-SAS/OCCT/tree/83f9abe9477af36e4ca218e1468068aed052779f).
   It patches pipe-shell, guide-trihedron and fillet code, stubs OS,
   stack trace and other facilities, disables signal conversion and changes
   STEP material handling. It prunes the source tree to **26 changed files**
   in each archive. Those files differ from upstream. Reconstruct the
   candidate tree by overlaying that archive's `OCCT-8_0_2/` onto the exact
   tag. Preserve both inputs and the build machinery. A rebuild from an
   already patched tree needs a recipe that avoids reapplying patches.
   No independent rebuild or source-to-binary attestation was performed.
3. All five archives contain 19 static OCCT libraries. Linux CLI also loads
   system C/C++ runtimes. The WASM archive adds four runtime libraries,
   each byte-identical to a library in the pinned SDK image. Audit
   [LLVM](https://github.com/llvm/llvm-project/tree/4434dabb69916856b824f68a64b029c67175e532)
   libc++, libc++abi and libunwind (Apache-2.0 with LLVM exceptions; retain
   component licenses and notices) and
   [wasi-libc](https://github.com/WebAssembly/wasi-libc/blob/161b3195fc2558d2b1ba3eb9ffae3b2b47407623/LICENSE)
   (Apache/LLVM, Apache and MIT, with separate musl, cloudlibc, allocator
   and FTS terms). Check compiler builtins and Rust runtime too. Archive
   membership alone cannot establish which objects survive final linking.

## Release blockers and proposed checks

* **Resolve the eight TKGeomBase files.** Four `.cxx`/`.hxx` pairs carry
  [commercial restrictions](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/ModelingData/TKGeomBase/GeomConvert/GeomConvert_CurveToAnaCurve.cxx#L3-L15).
  Both checked targets contain the four headers and compiled archive
  members. [Upstream's response to #1564](https://github.com/Open-Cascade-SAS/OCCT/issues/1564#issuecomment-7455876539)
  confirms LGPL coverage for compiled DLLs/shared libraries and leaves
  direct use of these headers under review. Obtain written clarification
  for modified, statically linked native/WASM builds and distribution of
  corresponding source, or secure appropriate separate terms.
* **Complete the notices.** Retain copyrights, [LGPL 2.1](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/LICENSE_LGPL_21.txt)
  and [the exception](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/OCCT_LGPL_EXCEPTION.txt)
  from `share/doc/opencascade`. The exception covers header material in
  object code subject to prominent acknowledgment. Name OCCT and its terms
  prominently with every copy, including the browser download and any
  in-app copyright display. Check modification notices and dates (§2) and
  source access (§4). Include embedded notices such as
  [Delabella MIT](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/ModelingAlgorithms/TKMesh/BRepMesh/delabella.cpp),
  [Lucent strtod](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/FoundationClasses/TKernel/Standard/Standard_Strtod.cxx),
  [Unicode v3](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/FoundationClasses/TKernel/NCollection/NCollection_UtfIterator.lxx),
  [FlexLexer](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/FoundationClasses/TKernel/FlexLexer/FlexLexer.h)
  and the [Bison skeleton exception](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/DataExchange/TKDESTEP/StepFile/step.tab.cxx#L14-L44).
  This targeted inspection leaves a full third-party scan outstanding.
* **Demonstrate replacement.** Follow [OCCT's static-link warning](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/adm/cmake/OpenCASCADELicense.cmake#L17-L25)
  and review §6(a)/(d) with counsel. Alongside each artifact provide
  complete modified library source, build scripts, toolchains and enough
  application source and/or linkable objects to rebuild against a changed
  library. Permit user modification and reverse engineering for debugging
  those changes. Test in isolation: modify OCCT, rebuild the bridge and
  CLI/native binary, then regenerate the WASM and matching bindgen glue
  and run the worker smoke/export via local hosting. Ensure signing, caching
  and packaging allow replacement. The verified build scripts deliberately
  pin one binary; a separate documented local rebuild path is still needed.
* **Keep other rights separate.** Review active Rust graphs, bundled data,
  fonts, desktop components and asset notices. [M0 fixture restrictions](../m0/notices.md)
  still apply to private models, derivatives and screenshots independently
  of software licenses. This is engineering evidence for review, not legal
  clearance or permission to publish.

[Active Rust inventory](evidence/licenses.tsv), generated with
`python3 scripts/inventory.py`, includes build dependencies and declared
license expressions. A/B are the historical browser hosts, C the worker,
D CLI, E Native, F WebView, G WebGPU, H WebGL2 and I dual. This is a review
list, not a list of linked objects. The script also checks the UI graphs for
kernel leakage, the worker for UI dependencies and the wgpu hosts for
version divergence.
