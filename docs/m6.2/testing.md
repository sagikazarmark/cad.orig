# Reproduce the private editor study

Start: clean `main` at `2e53da95c5c07abf3579f61cd8ca0f7a2687cca7`.
The [plan](plan.md) was committed at `d4485e4` before implementation.
Transaction boundary `696550b`, vertical slice `3d63669`, operations
`dff912e`, inspector and replacement `1f363c4`, final application
`63256a8bab5df862925d5932bd363a27637e7eca`. See `3a9d65e` and `fdb2a88`
for the browser and archive gates, `e5737a1` for the extra history run,
and `c321773` for the final summary and plain-tab smoke.
[Results](decision.md) ·
[Timings](measurements.md) · [Screens and next steps](handoff.md).

## Local commands

Linux x86-64, repository `devenv shell`, Rust/Cargo 1.100.1, just 1.59.0,
Node 24.22.3, Playwright 1.66.1, Python 3.13.18, wasm-bindgen 0.2.130.
Use the [root quickstart](../../README.md), Chromium 157.0.8103.78, and
the [M6.1 reader setup](../m6.1/testing.md#replay): OCP 8.0.1.1 from
`cadquery-ocp-novtk==8.0.1.1.0`, lib3mf 2.5.0, assertions enabled.
Supply PrusaSlicer on PATH for the parent information checks only.
Use a fresh destination outside any existing evidence or profile.

On the evaluation machine the verified static candidate is in
`out/m6.2/dist`. The existing top-level `dist` is the earlier build.
To try the candidate without rebuilding, run this from the checkout
and open [New Part](http://127.0.0.1:8785/studio/?parts&new) in a
disposable profile:

```sh
devenv shell -- python3 -m http.server 8785 --bind 127.0.0.1 --directory out/m6.2/dist
```

For a full rebuild and fresh evidence:

```sh
devenv shell
npm ci
export ENGINE=podman CHROME="$(command -v chromium)" SOFTWARE=1
export PYTHON="$PWD/out/check2/bin/python"  # or existing reader interpreter
mkdir -p out
dir=$(mktemp -d "$PWD/out/editor.XXXXXXXX")
just editor-full "$dir"
# Optional alternate browser; require a matching frame under Xvfb:
HEADED=1 LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a -s '-screen 0 1600x1100x24' just editor-firefox "$dir"
just editor-bundle "$dir" "$dir/private.zip"
just editor-artifact "$dir/private.zip"
```

`just editor-summary` reads the checked-in evidence with Python stdlib
only. `just editor-artifact` defaults to the local repository ZIP. Use
only trusted archives. `just editor-full` composes `editor-state`,
`solid-full` (including verified CLI, SDK worker, readers and parent
gates), `editor-ui`, `editor-faults`, `editor-storage`, `editor-readers`,
`editor-measure` and `editor-summary`. For individual runs supply the
same directory; the timing recipe takes a second argument
`"$dir/contract/designs/long.json"`. To exercise rollback set `READER_DIST`
to a preserved **M6.1** release before `editor-storage`. Without it the
test reopens without the flag on the candidate. Keep `PRE_DIST` unset:
the older M6.1 compatibility script uses that variable for a pre-v1 reader.
The projects workflow runs the native, state and recorded evidence subset.
No remote workflow run was requested.

## Evidence boundaries

* **Creation**: `plate` and `other` in `scripts/editor62.mjs`. Each
  journey begins on a blank page. Only rendered controls, form input and
  ordinary project prompts author the Designs. No JSON import, built-in
  example, fixture injection, transcript player or CLI in either run.
  The debug query exposes accepted intent, job and frame counters for
  observation. The harness disables WebGPU to exercise WebGL on software
  Chromium. It records source from the current worker configuration,
  actual downloaded files and a separate `*.log.json`. A null command
  denotes an initial or reopened Design. Each following command comes
  from the accepted UI receipt. No history is reconstructed from IDs.
* **Fixture handoff**: `wide` (1440×960) and `narrow` (390×844) load
  plate/common via the file input. Browser setup supplies files and
  accepts native prompts. Tab traversal, text keys, Escape, Shift+Tab,
  Enter and select keys operate the page. A composing key event probes
  the shortcut guard. `storage62.mjs` also sends Chromium composition
  through CDP. Neither proves OS IME or screen reader usability.
* **Faults**: `faults` interposes on real worker messages and IndexedDB
  transactions in a separate context. It aborts a save, delays one
  completion, races two tabs, delays an artifact and previews, substitutes
  a trap reply and withholds a reply past the watchdog. It exercises
  editor controls separately from the geometry corpus. `storage62.mjs`
  uses four browser launches on one temporary origin and profile.
  A separate 390 px tab without diagnostics changes a cylinder to Ø12,
  checks the downloaded source and verifies the debug payloads are empty.
  Never include these profiles in a handoff.
* **Replay**: `scripts/replay62.py` starts a fresh `cad solid replay` on
  each nonempty command prefix and compares the entire Design. Every
  state gets `solid explain` and `generate` in fresh processes. Compare
  frame keys and origins, configuration, single-root inventory, volume
  or failure code. The comparison includes every accepted step of the
  four logged tours. Fault probes, performance loops and Firefox smoke
  are separate tests. Extract every tour backup with `cad project extract`
  and check its active Design. Export both current v2 plans through
  `cad prepare export` and reject the two stale backups even with explicit
  recentering acceptance.
* **Files**: `scripts/read62.py` uses the independent M1 readers without
  linking the application. Expectations come from the analytic dimensions
  in the plan. OCP transfers STEP roots in millimetres and checks validity,
  one solid and shell, bounds, cylinder axes and extents, volume and point
  classifications. Binary STL is compared facet by facet to transformed
  Core mesh vertices. Check nondegenerate triangles, oriented edge pairs,
  vertex links, connectivity, signed volume, drill rims, window corners
  and case sections. Inspect OPC members and transforms and independently
  read 3MF through strict lib3mf. The checks reject stale diameter, stale
  bracket and window positions and a reflected window expectation per
  target. Privacy checks cover expected package structure and selected
  forbidden strings. This is a bounded test, not a general leak scanner.

## Execution notes

Used split local runs. The root volume was short of space. Builds used
isolated executable tmpfs copies with locked dependencies, shared existing
npm modules and verified cached OCCT archives. `npm ls --depth=0`
confirmed the installed packages. A separate offline `npm ci --ignore-scripts`
in a fresh directory resolved the same locked versions. One build at a time per target.
Native work went through `scripts/verified.sh`, release Studio through
`scripts/ui.sh studio`, and worker through `scripts/worker.sh` and its
pinned SDK with Podman. SDK Clippy needed network access for its ephemeral
component install after the offline attempt failed. Parallel shell setup
occasionally reported a missing temporary export file. Reran format,
WASM Clippy and actionlint 1.7.12 separately. No dependency changes.

The initial single-box slice exported 9216 mm³ after a local reopen.
The first keyboard harness jumped to controls; the final script traverses
by Tab. Other harness corrections included a native select picker, project
session reset, exact-float assertion, hidden header and ambiguous row
selectors. A failed same-operand intersection was isolated separately
in the [upstream review](upstream/issues.md). See the
[gate excerpts](evidence/gates.txt). Baseline summaries read historical
artifacts. Live M6.1 replay, native, worker and reader checks ran separately
before and after the implementation.

Final Studio WASM SHA-256
`20a0a4cf2cb8040a8e9b42fa2a72f4b30d3d4ea0588bf2de39c89fa3fda4dc07`,
worker `3b3b2e3eb3f8e517eef70a8af39744ef3b1436b54fc769b0e8f7422484af9cca`.
Profile-memory Studio `8041084d51a80d2fe7602977c879437a0a7ce1be8b64efb77563ad4890fc23c8`
uses the same worker. Verified native CLI
`3bd3e19ec4c03017aa8892fbe5a70195196ddc485d00fb23f33593d11bf6fe0f`.
The M6.1 Studio rebuilt from `git archive` matched the pre-existing WASM
`8062a49133c00c576c64a37822f28ca32c295b4ff2397beccd073135d7b07be9`.
M6.1 worker `f00bd33b3b2c084c7c929f2386e021f1d2a69e595ecb2a97178b48ec76af959d`.
The on-disk browser test ran with each reader and with the candidate
without `parts`. The checked-in `restart.json` records the M6.1 run.
Only synthetic projects were used. Preserve real profiles separately.
