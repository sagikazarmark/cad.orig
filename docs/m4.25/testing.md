# Verification and replay

> **Archived replay.** Except for the offline `just summary`, use a
> [historical checkout](../viewport.md#historical-checkouts) for these recipes.
> For the published crates, run [the current checks](../viewport.md#checking-an-update).

Use the candidate setup in `projects/dioxus-viewport/CONTRIBUTING.md`
and, for integration only, the [parent release environment](../m4/testing.md).
Start in the root. Use a fresh temporary directory outside the checkout
with enough build space. Do not select any private inputs. Recipes leave
the printed temporary directories for inspection.

```sh
just summary                   # offline reports only
just standalone                # tracked directory snapshot, just --list and just check
just external-consumer         # fresh sibling app with its own lock, WASM and browser
just viewport-workflows        # actionlint
just profile-viewport          # root npm ci and CHROME required
ENGINE=podman just disposable-integration
just virtual-display "$stage"  # optional, printed integration directory, requires Xvfb
REVERSE=1 just virtual-display "$stage"
```

Integration needs Podman or Docker, verified OCCT archives, Chromium,
PrusaSlicer, Python with OCP and lib3mf and working driver libraries. Set
`CHROME`, `PYTHON` and `OCCT_CACHE` to absolute locations. Set `ENGINE`
explicitly and keep normal network access for initial Cargo resolution
and SDK provisioning. No deployment command is part of verification.

## What ran

Linux x86_64, tool versions in [plan](plan.md), Vulkan driver 595.112.07,
Binaryen 133, actionlint 1.7.12. Used the installed Nix project profile
plus independently installed tools. Empty build targets for candidate and
external consumer; ambient registry cache, no parent target or Cargo
configuration. `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
CARGO_BUILD_JOBS=6`. Historical checks and current results are separate.

1. `git status --short --branch`, `git rev-parse HEAD`, `sh scripts/check35.sh
   summary`, `sh scripts/check4.sh summary`. `cargo metadata --locked
   --format-version 1` before and after compared byte-identically (977
   resolved packages, 16 local members, default preview; SHA-256
   `ed6f303036f1c0ad65965b1a3ccef9f71f28732e7887fc932e9639182e9f9851`).
   The separate `--no-deps` output also compared byte-identically.
   [Provenance](evidence/provenance.json) records the digests of these
   path-sensitive snapshots on this machine, both lockfiles and delivered
   JS, HTML and CSS. Compare metadata on the same host and paths.
   `cargo build --locked --release` passed at the parent root. No change
   to `Cargo.toml`, `Cargo.lock` or `crates/`.
2. Copied only `projects/dioxus-viewport/` to a new temporary directory,
   updated the checks during debugging, and verified every tracked file
   with `cmp` against that copy. Ran `just --list`, `just check`,
   `just test-platform`, `cargo run --locked --release -p viewport-core
   --example picking`. Recipes in `projects/dioxus-viewport/justfile`
   include locked metadata, normal native and wasm trees, separate backend
   checks on renderer and facade, expected wasm compile errors with neither,
   native renderer without browser features, native and Web Clippy and
   docs. Native/WASM distinct names: core 23/23, renderer 65/54, facade
   66/145. No Dioxus in lower layers. `viewport-core` uses transitive
   Serde via math dependencies; bincode is optional. The core-only run
   passed 6 tests, workspace all-features passed 31, separate [Vulkan
   tests](evidence/vulkan.txt) passed 2. [700 sampled rays](evidence/rays.csv)
   matched exhaustive picks. [Build excerpts](evidence/build.txt) include
   the intentional missing-backend errors. Cargo 1.100.1 staged unpublished
   siblings in a temporary registry and compiled all three packaged sources.
   [File inventory and hashes](evidence/packages.json): 11/12/11 files in
   core/renderer/facade. The missing URL warning is expected. No registry
   push or `--no-verify`. The production demo passed WebGL2 on SwiftShader:
   local-only requests, MIME, reload, rendered pixels, face pick, presets,
   translation and cancellation, rotation, local binary facet, malformed
   and oversized files, six remounts with loss of all 18 old contexts.
   An earlier SVG bounding-box click timed out once. The test now waits
   for projection changes and capture before moving.
3. `just external-consumer` passed with `CARGO_NET_OFFLINE=true` using
   the populated registry cache. `cargo generate-lockfile` resolved a
   separate graph (including distinct tokio and toml_edit versions), then
   locked release build, wasm-bindgen, actual Chromium WebGL2 rendered
   pixels, reload and local-only network checks. Only Dioxus and facade
   directly. No workspace patch. `just viewport-workflows` passed.
   The installed tools replaced CI provisioning; no hosted workflow,
   `just setup-ci`, Wrangler or STS invocation was run.
4. Disposable parent **stages** were run separately during development,
   rather than invoking the final aggregate a second time. Base was a
   `git archive f7115d5`; `python3 scripts/integrate425.py "$stage/candidate"
   candidate` staged `73feec5` plus the candidate compiler floor correction
   in `81b611a`. Same library sources as the delivered copy. Remaps are
   inside the archive only. `cargo metadata` asserts unique paths;
   `cargo tree -p studio --locked --target wasm32-unknown-unknown -e normal`
   and release compilation showed candidate core, renderer and facade.
   Worker build logged `viewport-core` under `/work/projects/...`.
   Matched profile overrides use each package's real name. The first
   candidate worker attempt rejected a 1.100 minimum. Lowered the floor
   to 1.97 and verified this consumer on the SDK's Rust 1.97.0. No full
   1.97 matrix. A recursive comparison of each candidate crate directory
   to the one built in the archive found no differences.
   A fresh alias run at `aa710b0` gave the same integration lock and crate
   files. Both locks have 986 entries; the only name/version substitutions
   are preview → viewport-core and view-wgpu → viewport-wgpu. Only the
   disposable root changes its default member to Studio.
5. Used a separate warm application target, copied locked `node_modules`,
   copied worker SDK cache, verified archives and `CARGO_NET_OFFLINE=true`.
   `sh scripts/ui.sh studio auto`, `sh scripts/ui.sh webgl webgpu`
   (combined for candidate), `sh scripts/worker.sh`, `sh scripts/profile35.sh
   profile dist`. Builds used Cargo's target locks; extra lab variants
   were built during preparation. The original distribution was untouched.
   Both matched worker probes `RESULTS=out/quick node scripts/worker4.mjs
   dist` passed after creating the destination. The result files were
   byte-identical.
6. Candidate `scripts/verified.sh cargo test --release --locked -p
   cad-runtime -p generators -p cad-kit --features generators/kernel`
   passed 60 tests. `SOFTWARE=1 node scripts/test05.mjs` passed
   [12 cases](evidence/backends.json), including WebGPU via SwiftShader,
   NVIDIA WebGL2, missing/null/rejected adapters, unavailable surfaces,
   linked/unlinked views, DPR and 20 top remounts, and real device destruction.
   `node scripts/recovery05.mjs` passed [stale replies, protocol and
   fault injection, restart and real GL context recovery](evidence/recovery.txt).
   `sh scripts/check4.sh smoke` passed [worker](evidence/worker.json),
   [tour](evidence/tour.json), [six independent pairs, coupon privacy and
   manifold checks](evidence/geometry.json). `NO_GPU=1 PROFILE_DIST="$PWD/profile"
   sh scripts/check35.sh smoke` passed short memory controls, [assembly
   and attachments](evidence/assembly.json), reference, scale and motion.
7. Both trees ran `RESULTS=out/quick/soak node scripts/subrack4.mjs
   soak profile`. Ran `sh scripts/compare425.sh "$stage/base"
   "$stage/candidate"` then the reverse order, saving the first paired
   directories before repeating. The driver invokes `node scripts/pick425.mjs`,
   `node scripts/gestures3.mjs dist` and `node scripts/subrack4.mjs bench
   dist` sequentially with WebGPU hidden. `scripts/evidence425.py` strips
   documents and traces, retaining samples and counters. See [measurements](measurements.md).
8. `RESULTS=out/quick node scripts/cancel4.mjs dist` in the candidate
   compared three 1,300-cancellation sessions. `just virtual-display`
   used the same two releases with a headed browser in Xvfb and forced
   native Vulkan WebGPU. These timings are separate from headless WebGL.
   Re-ran `just check` on the final isolated files and exercised the
   independently built triangle with the final browser driver.

Use the printed temporary directory as `stage`. The aggregate now also
runs `sh scripts/crossover425.sh "$stage"` on the two builds. That
diagnostic assumes compatible protocols; never distribute its mixed
directories. After the optional virtual display runs, re-export both
pairs to include their extra data. Use a fresh destination:

```sh
demo="$stage/candidate/projects/dioxus-viewport/demo/dist/public"
python3 scripts/evidence425.py "$stage" "$demo" "$stage/report" first
python3 scripts/evidence425.py "$stage" "$demo" "$stage/report/reverse"
python3 scripts/summary425.py "$stage/report"
python3 scripts/summary425.py "$stage/report/reverse"
```

The aggregate stages a clean npm install and cold worker directory by
default. The historical `check35.sh release` assumes the old package
names in check25 and dependency audits. It was not the candidate gate.
No new Firefox, WPE, Safari, physical-display, Desktop or Dioxus Native
run. Software WebGPU success is functional evidence only.

## Reading the result

`just summary` exits unsuccessfully on failed data checks, such as a
missing release sample, changed geometry during a warm move, nonzero
inverse-cycle drift or a retention limit violation. It prints each
33 ms verdict and marks timing increases over 10% for investigation.
A successful exit validates the archived report, including its recorded
misses. It does not grant performance approval. The parent CI runs that
offline report, actionlint, the clean standalone check and the independent
consumer. The SDK and GPU measurements reported here were local runs,
outside hosted CI.
