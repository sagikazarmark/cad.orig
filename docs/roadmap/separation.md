# Running and extending the two applications

[Local quickstart](../../README.md#local-quickstart) · [Product brief](../../PRODUCT.md)
· [Verification](execution.md#verification-matrix) · [M7 decision and evidence](receipts/M7.9.md)

## Which app opens my work?

Open the app that owns the edit. Save or download a backup before leaving
the tab. Both apps use the same local projects on the **same origin and
browser profile**. A standalone tab has its own unsaved work.

| Start or open | `/customizer/` | `/cad-studio/` |
|---|---|---|
| Plain URL | Restore the last local project if available; otherwise choose a component in the visual library. | Same restore behavior; fallback is `solid-part` in preview. |
| `?model=washer` or another installed generator | Edit settings, use presets and prepare. Gridfinity and the subrack have dedicated layout controls. | Inspect the generated design and its warnings. Settings are read-only even with `?parts`. |
| `?model=solid-part` or an imported solid | Read-only preview. | Preview by default. `?parts&model=solid-part` enables editing. |
| `?parts&new` | Both flags ignored. Choose a component from **Library**. | Start a blank part without restoring a project. Cancel returns to the requested model or default. `?new` alone does not enable editing. |
| `?model=assembly` | Edit placements, attachments and components. Fork a supported layout from its configuration. | Shared assembly editor. Editing a solid component requires `?parts`. |
| Mixed project | Edit configurations and assemblies; keep solid documents intact. | Edit assemblies and, with `?parts`, solids. Keep generator documents intact. |
| Empty or unknown `model` query | Search the library for an installed component. | Start the standalone default. |
| Unsupported imported model or version | Reject the import and retain the accepted work. | Same. In both apps, an unsupported inactive or trashed document also blocks loading the entire project. |

`model` selects a standalone session and skips automatic restore. The first
value wins for repeated keys. `parts` is a presence flag, so `parts=0`
also enables editing in CAD Studio. Use `theme=dark` for dark mode,
`multi` for three views and `debug` for diagnostics. See the executable
[route cases](../../scripts/routes7.mjs) and [isolated tasks](../../scripts/isolated7.mjs).

For **Open JSON**, a standalone UTF-8 design must fit within 1 MiB twice:
as supplied and as formatted by **Design JSON**. This protects the ability
to reopen it. The CLI can validate a compact design whose formatted copy
would be too large for the browser.

Solid designs support up to 32 features and 64 parameters. Remove unused
items in the originating editor before importing an oversized history.
Use **Save & projects** to save locally or download a private backup. **Previous
save** opens a recovery session; save it as a separate project to keep it.
Opening an editable copy uses a one-time transfer between same-origin tabs.
Opening a saved project transfers the requested project ID, document ID
and revision in memory. The other app reads the saved record and asks
before switching to a different revision or document. Focus and output
checks compare the saved record with the one opened in this tab.
Keep the original tab open until the copy loads. For installations without
the other editor, transfer the Design JSON file instead.

For an editing and manufacturing walkthrough, see the
[workspace review and regression checks](workspace-review.md).

The UI and worker build scripts emit gzip sidecars. From the repository
root, `caddy run --config web/Caddyfile` serves `dist` with gzip negotiation
and revalidation for unversioned assets. Deploy the worker and UI together,
including the sidecars. Keep the `.wasm` MIME type `application/wasm` and
return `Content-Encoding: gzip` only for the compressed representation.

Read-only refers to design editing. An accepted preview still supports
selection, saving the design, project backup, Prepare and permitted exports.
Check the source and plate before exporting. A raw full-layout STL or 3MF
places parts in a row that can exceed the bed. The default Gridfinity row
measures 354 mm. A plan uses separate bed coordinates. World STEP preserves
assembly poses. Reference geometry stays out of manufactured parts; editable
files and manifests can retain private source data. The subrack field
remains a study; only the checked coupon qualifies for its prototype path.

## Build and serve

Use the pinned developer shell, locked Node packages and worker container
from the quickstart. Run one of these commands from the workspace root:

| Command | Output |
|---|---|
| `just customizer-build` | `dist/customizer/` and `dist/cad/` |
| `just cad-studio-build` | `dist/cad-studio/` and `dist/cad/` |
| `just apps-build` | Both app directories, the shared worker and `target/release/cad` |
| `sh scripts/ui.sh forms` | Separate `dist/forms/` demo |

Serve only the chosen output directories under a common root on loopback.
Builds leave unrelated files in place. To test isolation, copy the chosen
app and `cad/` into a fresh root. Each app resolves `./engine-worker.js`
which loads `../cad/cad_worker.js`. Keep the worker, page and WASM from
the same build. Neither app needs a launcher or its sibling’s UI. The
IndexedDB name is `part-studio`; display preferences use `studio.display.1`.
Changing the port, host or profile changes which local projects are visible.

## Dependency graph

The [graph checker](../../scripts/graphs7.py) checks each root separately.
Run `python3 scripts/graphs7.py` to see its resolved edges and features.
The table lists direct workspace dependencies in the checked builds, plus
the external kernel binding `cadrum`. The last column adds edges when
`kernel` is enabled. The CLI, worker and native runtime already include
their kernel dependencies in the middle column.

| Package | Direct dependencies | Added by `kernel` |
|---|---|---|
| `customizer` | cad-workspace, cad-runtime, cad-documents, cad-prepare, generators, dioxus-parameters, parameters | |
| `cad-studio` | cad-workspace, cad-runtime, cad-documents, cad-solid, parameters | |
| `cad-workspace` | cad-runtime, cad-documents, cad-assembly, cad-input, cad-prepare, cad-project, cad-solid, dioxus-parameters, dioxus-prepare, parameters | |
| `forms` | cad-documents, dioxus-parameters, parameters | |
| `dioxus-parameters` | parameters | |
| `dioxus-prepare` | cad-prepare | |
| `cad-runtime/web` | parameters | |
| `cad-documents` | generators, cad-assembly, cad-prepare, cad-project, cad-solid, parameters | cad-kit, cadrum |
| `generators` | cad-assembly, parameters | cad-kit, cadrum, model |
| `cad-project` | cad-input, cad-prepare, parameters | |
| `cad-solid` | cad-input, parameters | cad-kit, cadrum |
| `cad-assembly` | parameters | cad-kit, cadrum |
| `cad-input` | parameters | |
| `cad-prepare` | — | cad-kit, cadrum |
| `parameters` | — | |
| `cad-worker` | cad-documents, cad-input, cad-kit, cadrum, model | |
| `cad-cli` | cad-documents, cad-assembly, cad-input, cad-kit, cad-prepare, cad-project, cad-solid, cadrum, model, parameters | |
| `cad-runtime/native` | cad-documents, cad-kit, model, parameters | |
| `model` | cad-kit, cadrum | |
| `cad-kit` | parameters, cadrum | |

The browser UI builds without OCCT. Its web runtime schedules work against
the worker. The worker, CLI and native runtime enable the kernel implementations
of the same registered designs. The worker and CLI use viewport data contracts
without loading the UI or renderer. `cad-prepare` needs only Serde for pure
planning. Its kernel feature adds geometry measurement and manufacture.

## Where to make a change

- **Add a layout using existing components.** Implement `Parameters`,
  `LayoutRecipe` and the kernel `Build` in `generators`. The disposable
  [stand recipe](../../examples/third.rs) uses the bounded primitive lookup.
  Register `layout::<generators::third::Stand>().family("Lab")` in
  [`entries()`](../../crates/cad-documents/src/lib.rs). `materialize`
  checks the registered design, expands typed
  parameters and resolves the resulting assembly with the full catalog.
  `just m5-third` applies this example and extends the catalog expectations
  only in a fresh copy. It exercises the generic form, CLI, worker, saved
  project, fork and independent geometry readers.
- **Register a plain part.** Use `entry::<T>()` and choose its manufacturing
  policy explicitly. `Build::MANUFACTURING` defaults to `None`, which
  blocks Prepare even if preview succeeds. For an unrestricted standalone
  part, see the [washer](../../crates/generators/src/washer.rs) and its
  `Some(cad_kit::Manufacturing::standalone)` policy. Keep layout and
  assembly eligibility with the catalog adapter. Run the
  [policy checks](../../crates/cad-documents/tests/policy7.rs) via `just m5-native`.
- **Resolve a component.** `cad-assembly` receives a `Resolver`.
  [The catalog binding](../../crates/cad-documents/src/assembly.rs)
  augments primitives with STEP references and solid snapshots, adapting
  `cad_solid::Document::keyed_frames` to anchors. Construction needs
  `BuildResolver` and a buildable component. Menu eligibility is separate.
- **Open or edit a project.** `cad_documents::project::Project::parse(bytes)`
  binds `cad_project::Project<R>` to the catalog. `encode()` checks the
  whole project. A mounted writer caches only checked design bytes.
  Projects with enclosure measurements anywhere, including trash, use v3.
  Otherwise a plan anywhere requires v2. Other projects use v1.
  `cad_documents::editing::accept` stages a solid command and checks mount,
  project, document and revision before publication. Keep browser storage
  and asynchronous conflict handling in `cad-workspace`.
- **Open Prepare.** The [browser host](../../crates/cad-workspace/src/prepare.rs)
  binds the accepted job and project target to one opening. It supplies
  checked `Source`, optional occurrence labels, `Availability` and scoped
  `Actions` to [the workspace](../../crates/dioxus-prepare/src/lib.rs).
  Selection and history belong to that opening. The [manufacturing adapter](../../crates/cad-documents/src/manufacturing.rs)
  derives policy from the retained job. `Material::measure` checks it again
  on export. A display label or an edited plan cannot grant permission.

## Verify and roll back locally

Run `python3 scripts/baseline7.py` with the [reader and browser prerequisites](execution.md#verification-matrix).
Keep the printed run directory private. Check the command list and exit
codes in `results.json`, input hashes and required reader reports before
accepting a build. `--verify RUN` checks the matched files only;
`--compare REFERENCE RUN` checks sizes and timing only. Run the separate
third-family exercise serially.

For rollback, use an accepted run from the [ledger](status.md). Verify the
`matched.json` digest against its receipt first. Use a fresh copy of the
entire set, including the CLI and lockfile. For example, in the developer
shell with `good` set to the absolute path of that run:

```sh
set -eu
python3 scripts/baseline7.py --verify "$good"
trial=$(mktemp -d "$PWD/out/rollback.XXXXXXXX")
cp -R "$good/matched" "$good/matched.json" "$trial/"
python3 scripts/baseline7.py --verify "$trial"
cp "$good/isolated7/customizer/local.cadproject.json" "$trial/example.cadproject.json"
"$trial/matched/cad" project validate "$trial/example.cadproject.json"
"$trial/matched/cad" prepare validate "$trial/example.cadproject.json"
python3 -m http.server 8786 --bind 127.0.0.1 --directory "$trial/matched/dist"
```

Use a fresh disposable browser profile. Open `/customizer/`, import the
copied project, check its design and saved plan, then export one plate.
Compare it with `isolated7/customizer/restored.3mf` from the same run.
Repeat with the `cad-studio` fixture and `/cad-studio/?parts`. Stop on
any mismatch. Keep newer work and original backups separate. Never serve
the project files, CLI or lockfile, or replace a personal browser profile.
The [distribution hold](../m1/distribution.md) remains in effect.
