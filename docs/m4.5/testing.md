# M4.5 verification

Run from the root, in `devenv shell`, with just 1.59, Node 24, Python
3.13, Chromium and the [M4 reader and worker setup](../m4/testing.md).
Use fresh local results directories. The scripts use only public synthetic
inputs. **Never publish an entire results directory:** it holds real browser
profiles, downloads, source-bearing manifests, IDB records and tool paths.

```
export ENGINE=podman CHROME="$(command -v chromium)"
export OCCT_CACHE="$PWD/target/occt-cache" CARGO_BUILD_JOBS=4
export PYTHON=/path/to/python-with-ocp-and-lib3mf
mkdir -p out
just summary                   # historical only
just project-summary           # archived M4.5 samples only
npm ci
just project-native
just project-lint              # also included in project-build
just project-build
just project-browser           # matching dist + native cad required
just project-firefox           # additional Linux restart and conflict check
just project-webkit            # WPE WebKit, two restarts and a two-tab conflict
```

For the full replay freeze a matching **pre-project** Studio and worker
before building the candidate. A separate checkout or archive of
`2da8921a6ff5b8712d46e7e296e455ff8b549001` with `npm ci`,
`sh scripts/ui.sh studio` and `sh scripts/worker.sh` suffices. Use
different Cargo targets if building concurrently. Run times in isolation.

```
export BASE_DIST=/absolute/path/to/baseline/dist
export RESULTS=$(mktemp -d "$PWD/out/projects.XXXXXXXX")
just project-full
# Optional repeat on an idle machine after the other gates finish.
mkdir "$RESULTS/quiet"
(
  export RESULTS="$RESULTS/quiet"
  "$PYTHON" scripts/fixture35.py "$RESULTS"
  node scripts/projects45.mjs baseline "$BASE_DIST"
  node scripts/projects45.mjs bench dist
)
python3 scripts/summary45.py "$RESULTS"
unset RESULTS
just summary
```

Full builds and runs the native, lint, UI and worker steps, then
`sh scripts/check45.sh full`. To reuse matching builds, pass `DIST`
and optionally `PROFILE_DIST` to the latter. `scripts/profile35.sh`
builds the instrumented UI next to a copy of the specified worker.
The [CI workflow](../../.github/workflows/projects.yaml) selects the
native, lint and offline recipes. No remote run is implied.

## What to inspect

* `project-native`: locked generator, runtime and parameter tests plus
  the verified native binary. [CLI checks](../../scripts/native45.py)
  cover output redaction, fresh destinations, invalid and oversized
  input, extraction and migration. Boundary tests exercise 8/9 documents,
  9 MiB/+1, 1 MiB/+1 standalone input, 256 KiB/+1 source, 384 KiB/+1
  combined and a heavily escaped design reopening within budget.
* [Persistent Chromium](../../scripts/projects45.mjs) uses a static
  loopback server and real origin-scoped storage. `smoke` covers the
  complete demo including a new browser process, fresh-profile import,
  duplicate names, two forks, reverse source navigation, restored trash,
  history isolation, a mixed eight-document backup, repeated import,
  migration, CLI round trips, dark narrow layout and keyboard focus.
  The resulting `compare.png` and `narrow.png` show synthetic inputs.
* `failures` (also in smoke) opens the panel with the startup list read
  still pending, holds IDB completion callbacks, defers one
  worker preview response, changes active identity and trashes a document during
  pending work. It checks stale responses, actual two-tab CAS, delayed
  reload, stale writes after deletion, session rescue, corrupt head,
  future format, quota exception, real transaction abort after the final
  put, abrupt browser termination and deliberate recovery. The Linux driver
  verifies the disposable profile in `/proc` before sending SIGKILL to
  its Chromium browser process. The quota and disabled
  storage faults are injected in the automation page. The driver also
  accepts a multi-solid STEP as editor input, checks modeling failure,
  reloads the committed input with downloads still gated, then opens the
  previous state. IME coverage is a composing Escape event. The washer
  verifies Ctrl+S followed by a rejected Schemaform value. The attached
  plate uses the M3 projected handle path to distinguish a held preview
  from the one accepted move at release.
* [Firefox](../../scripts/firefox45.mjs) uses stock Firefox and geckodriver
  under Xvfb with a fresh temporary profile. It creates a project and
  duplicate via the UI, supplying default values for the test prompts.
  It starts another browser process on the same profile and compares
  backups. A concurrent reorder wins over a stale switch. It checks
  both the rescue download and the saved winner after reload.
  This additional recipe does not require the independent CAD readers.
* [WebKit](../../scripts/webkit45.mjs) uses Playwright under Xvfb. Set
  `WEBKIT` to the WPE `pw_run.sh` launcher or use Playwright's installed
  WebKit. It runs three browser processes in succession on one disposable
  profile and loopback origin. After the first restart it compares the
  downloaded project with the original, then reorders the documents in
  a second tab. The stale tab must report Conflict and download its own
  unsaved selection. The test reads IndexedDB to check that the winning
  revision advanced once and retained the original as its previous save.
  After the second restart it compares the entire record and winning backup
  again. The profile and downloads are discarded.
* [Geometry reader](../../scripts/verify45.py) uses the M4 analytical
  sections, OCP world poses/volumes, lib3mf build items, STL triangles,
  GLB normals and exclusion checks on the two worker bundles and two
  CLI jobs generated from extracted reimported documents. Hand-entered
  expectations: nominal coupon, loose-fit rack, root translated +5 mm
  in X including every child. Inspect the complete source marker in the
  private backup and its absence from an active-only download, loose
  STEP and nested coupon ZIP entries. Binary STEP equality is unnecessary.
* `soak`, `baseline` and `bench`: see [measurements](measurements.md).
  To run one driver, set `RESULTS`, prepare the fixture with
  `"$PYTHON" scripts/fixture35.py "$RESULTS"` and run
  `node scripts/projects45.mjs MODE DIST`. Give
  soak the allocator distribution and baseline the old one.

## Separate legacy gates

Use the [M3.5 clean source procedure](../m3.5/testing.md) with the
[M4 environment](../m4/testing.md), including PrusaSlicer, Firefox,
geckodriver, WPE and Xvfb. In a **fresh tracked archive** run
`just legacy-release` (sets `SLICER_INFO_ONLY=1`) without NVIDIA
overrides. With accelerated WebGL2 restored run `just configurator`
on the matching distribution. No printer or toolpaths. Never direct
old scripts at archived evidence. See [decision](decision.md) for
which gates ran on which builds.
