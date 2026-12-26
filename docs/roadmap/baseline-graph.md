# M7.0 · Cargo and source boundaries

Observed at `ec73ab67600ce0512d3857f13c5cbd013ab6f019` in the candidate checkout.
The starting edits to `README.md`, `PRODUCT.md` and `docs/roadmap/` leave the
manifests and lockfile unchanged. Cargo and rustc 1.100.1, Linux x86-64,
`Cargo.lock` SHA-256 `e6b450a2c54016d9e23f5969f1a30b6d71a07f36493fbcf371e0a78e527b70d7`.

## Reproduce the graph portion of H

From the repository root in `devenv shell`, run `python3 scripts/graphs7.py`.
For a private capture:

```sh
mkdir -p out
run=$(mktemp -d out/graphs7.XXXXXXXX)
python3 scripts/graphs7.py > "$run/features.json"
```

[graphs7.py](../../scripts/graphs7.py) runs one `cargo tree --locked -e normal,build`
per row. The JSON gives the command, direct edges between local packages plus
`cadrum`, and each distinct `[package identity, enabled features]` pair. Local
paths must match this checkout's `crates/<package>` layout and are omitted
from the capture. A failed check exits nonzero. Keep running
[graphs2.py](../../scripts/graphs2.py) for published viewport versions, source
uniqueness, Lab backend variants, demo and the separate `native` viewer.

Resolver 2 can unify features across selected packages. A single workspace
tree would hide differences such as the CLI enabling PNG. The workspace's
default member is `cad-runtime`, with neither adapter selected. The rows below
use package defaults plus the named adapter where shown. Wasm means
`wasm32-unknown-unknown`; host is the triple from `rustc -vV`. Counts are
observations only. All seven passed.

| Root | Platform | Direct local dependencies and `cadrum` | Resolved features of interest | Pairs |
|---|---|---|---|---:|
| `studio` | Wasm | `cad-runtime`, `dioxus-parameters`, `generators`, `parameters` | runtime `web`, Dioxus `web`, viewport and renderer `webgl,webgpu`; no kernel | 294 |
| `dioxus-parameters` (forms) | Wasm | `generators`, `parameters` | Dioxus `web`; no runtime, viewport or kernel | 253 |
| `cad-worker` | Wasm | `cad-kit`, `model`, `generators`, `cadrum` | `generators/kernel`, `cadrum` flags empty | 112 |
| `cad-cli` | Host | `cad-kit`, `model`, `generators`, `parameters`, `cadrum` | `generators/kernel`, `cadrum` `default,png` | 134 |
| `cad-runtime --features native` | Host | `cad-kit`, `model`, `generators`, `parameters` | `generators/kernel`, transitive `cadrum` flags empty | 107 |
| `cad-runtime --features web` | Wasm | `parameters` | Dioxus `minimal` without `web` in isolation; no catalog or kernel | 116 |
| `generators` | Wasm | `parameters` | no kernel or UI | 33 |

`generators/kernel` adds `model`, `cad-kit`, `cadrum` and optional `anyhow`.
`model` depends on `cad-kit` and `cadrum`; `cad-kit` depends on `parameters`
and `cadrum`. `parameters` has no local dependency. Studio, both runtime
adapters, worker and CLI resolve `preview` as `dioxus-viewport-core` with
`stl,wire`. This shared scene type is the only Dioxus package permitted in
the kernel rows. Studio and forms still get the **same headless catalog**.
Both enable `serde_json/arbitrary_precision` alongside `float_roundtrip`;
the other five rows resolve `float_roundtrip` without `arbitrary_precision`.

This checks Cargo resolution, excluding dev edges. It cannot prove which
symbols end up in a binary, exercise SDK linking, or distinguish the library
from a binary in the same package. Review changes to the expected edges
with each extraction and add isolated domain checks as packages appear.

### Negative control

Run in the same shell. The original trees must pass first. Adding entries to
in-memory copies produced `unexpected kernel dependency: cadrum` for Studio
and `unexpected UI dependency: dioxus` for the worker.

```sh
python3 -B - <<'PY'
import subprocess
from scripts.graphs7 import WASM, check
for package, bad in [('studio', 'cadrum v0.9.3'), ('cad-worker', 'dioxus v0.7.10')]:
    tree = subprocess.check_output(['cargo', 'tree', '--locked', '-p', package,
        '--target', WASM, '-e', 'normal,build', '--prefix', 'depth',
        '--format', '\t{p}\t{f}'], text=True)
    check(package, None, tree)
    try:
        check(package, None, tree + f'1\t{bad}\t\n')
    except ValueError as error:
        if bad.split()[0] not in str(error):
            raise
        print(package, error)
    else:
        raise SystemExit(f'{package} accepted {bad}')
PY
```

## Consumers of `generators::`

Recheck with `rg -n 'generators::' crates scripts examples -g '*.rs'`.
Paths below are relative to each crate's `src/` unless indicated.

| Consumer | Calls and ownership today |
|---|---|
| Studio `main.rs`, `files.rs` | Catalog order and defaults, families, validation, layout eligibility and expansion, Gridfinity types and rack-specific controls; raw preflight, reference import and assembly migration. |
| Studio `assembly.rs`, `assembly/{component,interaction,grid,subrack}.rs` | Component menu and references, document and attachment editing, solid snapshot edits and project checks, family-specific layouts and forks. |
| Studio `part.rs`, `projects.rs`, `prepare.rs` | Solid commands, history and assembly snapshots; project limits, catalog validation, edit authority/acceptance and plan saves. Prepare takes `assembly::Editor` for the library, design and engine and tests `gridfinity-layout` for “Bin” labels. |
| `dioxus-parameters` | `bin/forms.rs` loads the catalog; `live.rs` tests compile defaults, presets and component schemas. Its manifest makes the catalog a normal dependency even for library clients. |
| `cad-cli` | `bin/cad.rs` handles discovery, budgets, validation, jobs and layout reports. `bin/cad/{project,prepare,solid,snapshot}.rs` use project, stock, plan, replay, frame and assembly APIs. Select `--bin cad` explicitly. |
| `cad-worker`, `cad-runtime` | Worker `lib.rs` preflights raw input; it and runtime `native.rs` call `generate_cached` and `prepare::kernel::transfer`. Runtime `tests/scheduler.rs` uses the catalog and stock/plan under the native gate. The web adapter sends requests. |
| Examples and benchmarks | `crates/generators/examples/{quality,prepare55,solid61}.rs` exercise jobs, stock/plans and preflight. `scripts/profile25{,-volume}.rs` use catalog and cached generation in staged examples. |

### Dependencies hidden inside `crates/generators/src`

- `lib.rs` registers concrete designs, ordered fields, expansion and gated
  builders; `lookup` keeps assembly v1 dispatch. `materialize` validates
  and resolves the expanded assembly. `generate_cached` adds BOM, prototype,
  instance and gauge metadata to jobs.
- `solid_part/commands.rs` calls `input::scan` using `project::DESIGN_BYTES`;
  `mod.rs` validates through the catalog, `editing.rs` transacts with projects
  and `frames.rs` implements assembly anchors. `assembly.rs` registers plate
  and washer for Add and also resolves internal subrack, reference, Gridfinity
  and solid types. `assembly/v2.rs` recognizes solids. `gridfinity.rs` and
  `subrack.rs` in turn produce assembly definitions.
- `project.rs` stores `prepare::Plan`, preflights input, normalizes numbers,
  migrates v1, validates each design and uses registry metadata for ordered
  comparisons. It checks historical fork eligibility separately from expansion.
- `prepare.rs` imports `packing.rs`. `prepare/kernel.rs` handles `stock`,
  `plate` and `plates`; `Material::from_job` reads the retained job, checks
  coupon metadata, expands layouts, excludes references and identifies
  restricted rack recipes while deriving manufacturing stock. Preserve the
  separate selection and prototype checks in `cad-kit/src/export.rs`.

## Paths, build and CI

- **M7.1:** `scripts/packing55/src/lib.rs` uses `#[path]` into `packing.rs`
  and, under `portfolio`, `prepare.rs`. Its separate workspace and lockfile
  feed `scripts/{packing55,portfolio}.sh` and `just m55-packing follow-packing`.
  The root Cargo graph cannot detect a broken path here. Check relative
  `include_str!` / `include_bytes!` paths to `examples/` when moving code,
  including assembly defaults (`mount.json`, `asymmetric.step`) and tests.
- **Registration and package filters:** `scripts/third5.sh` stages `git archive HEAD`,
  copies `examples/third.rs` and patches `mod gauge` and `entries()` in
  `generators/src/lib.rs`. The fixture also imports assembly and project APIs.
  This misses uncommitted changes. M7.5 must stage the working candidate and
  supply the additional family's expected catalog row in that disposable
  copy. Keep the unmodified ten-entry baseline exact in the normal suite.
  `examples/pad.rs` assumes `src/assembly/`.
  Check `justfile` project, m5, m55, solid, editor and Studio recipes,
  `scripts/check{1,2,4,55}.sh`, `upgrades3.sh`, `cli1.sh`, `m1-licenses.py`
  and both graph scripts for package names, feature flags and example targets.
  Historical `profile25*.py`, `profile35-base.sh`, `probe425.sh`, `workload25.sh`,
  `m1-relink.sh` and `compat646.sh` also assume specific paths or revisions.
- **UI and CSS:** `scripts/ui.sh` maps `studio` and `forms` to same-named
  binaries in different packages. Both use release `s`, fat LTO and web
  bindings; Studio overrides viewport core, `bvh` and `glam` to level 3.
  `web/{studio,forms}.html` load relative JS and `app.css`. `scripts/css.py`
  uses locked Wasm metadata to stage Daisy components and viewport source at
  `target/css-components`. `web/app.css` disables automatic scanning, imports
  `studio.css` and explicitly scans that stage plus `crates/{studio,dioxus-parameters}/src`.
  Both builds copy `target/app.css` regardless of `CARGO_TARGET_DIR`.
- **Matched assets:** `just studio-build` runs Studio, worker and `m5-cli`;
  forms is separate. Studio and Lab get `web/engine-worker.js` beside the UI.
  `cad-runtime/src/web.rs` opens `./engine-worker.js`; that module imports
  `../cad/cad_worker.js`. Keep protocol 1 aligned with `cad-worker/src/lib.rs`.
  `scripts/worker.sh` uses its pinned SDK, verified OCCT, `target/worker` and
  `dist/cad`; `scripts/verified.sh` provisions host OCCT for the CLI. Both
  UI and worker strip the Wasm name section unless `WASM_NAMES=1`.
  `scripts/profile35.sh` builds an instrumented Studio with copied release
  assets and worker; keep it separate from size comparisons.
- **Harnesses:** `scripts/{studio-ux,editor62,grid5,prepare55}.mjs` target
  `/studio/`; `storage5.mjs` and `prepare55.mjs` inspect generated JS for
  the `store.js` snippet bound from Studio `projects.rs`. `check5.sh` and
  `check55.sh` expect `studio/` and `cad/` under frozen distributions.
  `native45.py`, `native5.py` and `solid61.py` honor `CARGO_TARGET_DIR`;
  `snapshot63.py` defaults to `target/release/cad`.
- **CI:** `.github/workflows/projects.yaml` filters PRs on `crates/**`,
  manifests, selected scripts, examples, evidence and `web/studio.css`
  among other paths; it runs native, lint, summary, replay and contract
  recipes. `viewport.yaml` filters pushes and PRs on manifests, runtime,
  Studio, demo, Lab and selected tooling/assets; it runs CSS, viewport checks
  and Lab smoke. Both reach `graphs2.py` via `just`. Neither selects or runs
  `graphs7.py` directly. New app source paths, HTML, worker glue and scan
  roots need explicit coverage when targets move. Run the new check locally.
