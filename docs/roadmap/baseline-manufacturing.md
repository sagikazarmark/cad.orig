# M7.0 · Assembly, family and Prepare controls

Run from the repository root in `devenv shell` with a verified release CLI
from the checkout under test. The [script](../../scripts/manufacturing7.py)
uses Python 3.13 and the standard library. It does no builds or browser work.

```sh
run=$(mktemp -d out/manufacturing7.XXXXXXXX)
CAD="${CARGO_TARGET_DIR:-target}/release/cad" python3 scripts/manufacturing7.py "$run"
```

`CAD` may point to a preserved binary. Use a fresh directory per invocation.
`inputs.json` records SHA-256 for the CLI, script and 13 synthetic example
files. `cases.json` records each completed case and marks the first failure
before stopping. Expect 14 passes. Compare `cases.json` across runs with
`diff -u`; verify input hashes separately. Keep the directory private:
raw projects include fresh IDs, manifests include timings, and even a
reference-only STEP can appear in the configuration inside `bundle.zip`.
Exclude these raw files from byte comparisons. See the [distribution
hold](../m1/distribution.md).

## What the CLI checks

- **Assemblies.** `generate` retains `mount.json` v1. `snapshot frames`
  requires v2. `project pack` migrates rotations to XYZ while keeping
  project v1. `attached.json` resolves the same occurrences, with spacers
  at (±24, 0, 4) mm. Its missing-anchor control must report
  `assembly.anchor` on the parent anchor. A shared `solid/plate.json`
  snapshot has two occurrences with one geometry key. Forking the second,
  replacing it with `solid/ring.json` and extracting both checks independence.
- **Reference.** `interference` uses a preview job: both the STEP fixture
  and washer in `reference.json` participate in contact. The manual frame
  puts the washer at (12, 24, 15) mm with normal (0, −1, 4)/√17. The
  manufactured STEP has one washer. Prepare exports it flat, with the same
  local vertices and triangle count as the manufacturing 3MF. Its bed
  placement agrees with the standalone washer, whose occurrence falls back
  to `washer:1`.
- **Rack.** `materialize subrack.json` matches `subrack-fork.json`.
  Quantities distinguish study, reference and purchased parts. Ordinary
  `generate --format zip` permits private study solids. The field receives
  no prototype ZIP. Prepare leaves all five copies unplaced even on a
  500 mm bed. Forcing five legal, separated positions must produce five
  restriction errors on `--all`. The A1 fork has the same geometry keys,
  a different source, and an oversize rail. Removing the bearing's
  reference flag fails with `assembly.reference`.
- **Coupon.** `subrack-coupon.json` authorizes `key`, `slide`, `rail-gauge`
  and `head` together. Check the prototype ZIP member list and its plate
  against the bundle, then read the separate Prepare plate. Materializing
  the coupon preserves all four geometry keys. Its assembly fork receives
  no prototype ZIP. Copying the approved placements into that fork's
  own current plan must yield four restriction errors on `--plate 1`.
- **Gridfinity.** Compare `gridfinity-layout.json` materialization with
  `gridfinity-bom.json` quantities and the saved occurrence/definition
  pairs. Repacking the 150 × 150 × 256 mm bed reproduces the complete
  `prepare-small` plan after substituting its document ID. Export the
  saved `prepare-{a1,small,edited}.cadproject.json` plans directly:
  expect quantities `[5]`, `[3,2]`, `[5]`, matching source and geometry
  keys, saved turns, integer µm positions and corresponding 3MF matrices.
- **Refusals.** An excluded coupon specimen, overlapping copies, a changed
  geometry key, a nonexistent plate and a stale document revision must
  fail even with `--accept-recentering`. Missing plate 2 on the coupon
  currently reports `No placed copies`. Each rejected command must exit 1,
  emit the expected JSON diagnostic on stderr, leave stdout empty and
  create no destination.

`cad inspect` reads STEP using the generator's kernel. The script checks
dimensions and volumes within `1e-5` and frames within `1e-8`. It reads
prepared 3MF XML directly, comparing transforms and world bounds within
`1e-6` and rounding local vertices to six decimal places, following
`verify1.py`, `verify3.py` and `verify55.py`. Nominal Gridfinity plate
height is 6.25 mm; the conservative stock report can show 6.251 mm.

## Existing readers and remaining boundaries

Use the [reader environment](../m1/verification.md#reproduce) with
`PYTHON` pointing to its executable. These commands reuse the outputs above:

```sh
"$PYTHON" scripts/verify1.py --require-lib3mf "$run/mount/bundle.zip" >"$run/mount-reader.json"
"$PYTHON" scripts/verify3.py attached examples/attached.json "$run/attached" >"$run/attached-reader.json"
"$PYTHON" scripts/verify_reference3.py "$run/reference/bundle.zip" >"$run/reference-reader.json"
node scripts/stock7.mjs "$run" >"$run/stock7.log"
```

The readers independently check STEP solids and features with OCP; the
first two also verify print meshes. Keep the following checks separate.
Use fresh `RESULTS` paths per command and matched assets for browser work.
The M5 and M5.5 readers also require `prusa-slicer` on `PATH`.

| Existing command | Additional coverage |
|---|---|
| `just project-native`, `just m5-examples` | `native45.py` checks migration, redaction and fresh destinations. `native5.py` covers Gridfinity presets, placement, interference and project extraction. |
| `just m55-native` | `native55.py` checks rack and fork refusals, extra/excluded/split coupons, saved vs fresh A1 placement, stale review, partial export, recentering and privacy. |
| `just m55-browser`, `just m5-check` | `prepare55.mjs` and `grid5.mjs` drive the UI. `verify55.py` compares native/worker plates, manifold volume and vertices with the original row export. `verify5.py` checks STEP fit, placement, GLB and print meshes. |
| `just studio-snapshots DIR` | `snapshot63.py` exercises shared definitions, detach, replacement, rotated frames and world STEP. It assumes `target/release/cad`. |
| `RESULTS="$run/worker" node scripts/worker4.mjs "$DIST"` (create `$run/worker` first) | Direct worker request for an unauthorized rack prototype; the CLI has no `--format prototype` selector. `scripts/check4.sh smoke` additionally builds and runs the historical subrack tour and `verify4.py` coupon privacy and geometry checks. |

`prepare` generates a preview job, then measures manufacturing meshes from
retained solids in `generators/src/prepare/kernel.rs`. The CLI preflights
source errors before calling `Material::export`. A CLI refusal alone cannot
prove that a forged direct worker request fails inside `transfer` or that
the independent checks in `cad-kit/src/export.rs` still hold. The
[direct worker test](../../scripts/stock7.mjs) submits CLI plans to the
matched browser worker, including legally positioned restricted copies,
a coupon transplant, invalid and stale plans, partial prototype and reference
requests. It checks refusals have no bytes and accepts the full approved
coupon. Keep original input text when sending the fork: JS number conversion
can turn `0.0` into `0` and change the source digest. These controls establish no
physical fit, printability or release approval.

Compare the six `stock ` lines of the resulting log across matched worker
builds, including bounds, basis and ordering. The integrated runner puts
`stock7.log` in the run root alongside `manufacturing/`. Use `diff` on
these lines on the same target. Use the independent geometry tolerances
above across targets. Keep the logs private.
