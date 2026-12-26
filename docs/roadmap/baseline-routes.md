# M7.0 · Studio routes and session behavior

Source baseline: `ec73ab67600ce0512d3857f13c5cbd013ab6f019`. This describes
the combined local app, before the split in [M7](m7.md). The tables trace
the code; use the [runbook](execution.md) and batch receipt for execution
results. The private evaluation and editing gates in [D6](decisions.md)
still apply.

## Reproduce the browser checks

From the repository root in `devenv shell`, with the locked Playwright
dependencies and a **matched** Studio UI and worker from W:

```sh
node --check scripts/routes7.mjs
CHROME="$(command -v chromium)" CHROME_ARGS="--enable-unsafe-swiftshader --use-angle=swiftshader" node scripts/routes7.mjs
```

By default [routes7.mjs](../../scripts/routes7.mjs) uses the read-only
[browser05.mjs](../../scripts/browser05.mjs) loopback server on an ephemeral
port with `DIST=dist`. To reuse a local server, set e.g.
`BASE=http://127.0.0.1:8785` on the same command; the path tested is always
`/studio/`. `CHROME` selects the executable. The example requests software
WebGL2; the harness hides WebGPU. It prints browser version, inputs and
per-case results, and exits nonzero on failures, page/console errors or HTTP
errors. Each case gets a fresh non-persistent Chromium context. Only the
steps within a case share storage. Downloads stay in temporary browser
storage. Inputs: `examples/mount.json`, `examples/solid/{plate,ring}.json`,
and generated JSON for a washer, a plate snapshot, a mixed v1 project and
bad versions. No existing profile or project is needed.

The checks cover the table below, standalone replacement prompts, project
and design imports, backup contents, blank creation, keyboard undo/redo,
the assembly edit gate, read-only Prepare entry and manifest export. The
test compares design data and active documents; a new project ID must
differ on import and remain stable on restore. It reads debug revisions
to wait for matching frames, excluding timings and GPU counters from
comparisons. It checks same-context reload and history; process restart,
storage fault injection, export geometry and physical devices have separate
checks. Selector-sensitive surfaces include `#model`, `#save-status`,
`footer output`, `#part-text`, `#row-p1`, file labels, the project panel,
`main[data-engine]` and `.stage section[data-frame]`. Preserve the behavior
when adapting these selectors.

## Initial navigation

[Studio boot and dispatch](../../crates/studio/src/main.rs) reads the
browser's `URLSearchParams`. Names and values are case-sensitive. `model`
and `theme` use the **first** value. `parts`, `new`, `multi`, `debug` and
`uncached` use **presence**, so `parts=0&new=false` still opens a blank part.
Unknown parameters and the fragment do not select a document.

| `/studio/` suffix | Fresh profile | With a saved local project |
|---|---|---|
| none | `nuc-rackmount`, session only | Restore last project's active document; solid read-only |
| `?parts` | Same rack, New Part available | Restore last active document; solid editable |
| `?new` | Same as no flags | Restore allowed; local installation removes `new` |
| `?model=washer` | Flat washer, editable fields | Same; bypass restore |
| `?parts&model=washer` | Same washer plus New Part | Same; bypass restore |
| `?model=solid-part` or `?new&model=solid-part` | Read-only default block | Same; bypass restore |
| `?parts&model=solid-part` | Editable default block | Same; bypass restore |
| `?model=` or unknown model | First catalog entry, rack | Even an empty or unknown `model` bypasses restore |
| `?parts&new` | Blank, cancel returns to rack | Same; bypass restore |
| `?parts&new&model=washer` | Blank, cancel returns to washer | Same; bypass restore |

Except for blank startup, the selected default is submitted immediately.
Listing the library is asynchronous. Only an absent `model` and a nonblank
start request restore. A valid last entry, a current read ticket, no active
project and no draft are required. The initial rack can therefore precede a
restored document. Opening Projects refreshes the list without canceling
startup; edits or explicit opens can invalidate the pending read.

`parts` is captured at boot. Blank mode defers the initial worker, hides and
inerts the header actions, and offers Box, Rounded box, Cylinder, Obround,
Stepped and Tapered. The Box starts at 40 × 30 × 5 mm. Cancel a shape draft
to return to the chooser; cancel the chooser to resume the underlying
design. Apply of the first shape replaces the standalone solid slot or adds
a project document. **The URL still contains `new` after standalone Apply**:
reloading that link starts blank again if the user accepts leaving.

### Defaults and dispatch

The [catalog](../../crates/generators/src/lib.rs) supplies every generator
option in registration order. Boot uses the entry's `defaults`. Create
groups the same entries by sorted family (`Assembly`, `Gridfinity`, `Parts`,
`Rack`), with Gridfinity expanded. Create becomes Add design in a project
and is absent in the solid workspace. The separate forms demo uses
[`/forms/?washer`](../../crates/dioxus-parameters/src/bin/forms.rs).

| Catalog order | Default and workspace |
|---|---|
| `nuc-rackmount` | Paired NUC7 left / NUC8 right, generic form |
| `enclosure` | 96 × 64 × 32 mm, generic form |
| `nuc-gauge` | NUC7, 0.3 mm clearance per side, generic form |
| `washer` | 12 mm outside diameter, 5.4 mm bore, 2 mm thickness, generic form |
| `solid-part` | One `block` box, sides linked to `size` = 10 mm; gate below |
| `modular-subrack` | Reinforced3U, two bays, coupon off; specialized rack editor |
| `assembly` | [Mount](../../examples/mount.json) upgraded to v2; assembly inspector |
| `gridfinity-bin` | PS1 1 × 1 × 3, generic form with dimensions |
| `gridfinity-baseplate` | PS1 3 × 2, generic form with dimensions |
| `gridfinity-layout` | PS1 3 × 2 filled with bins a–d; specialized grid editor |

`theme=dark` starts dark; otherwise light. One isometric orthographic view,
edges on, no explosion, all parts visible, full assembly and STEP selected.
`multi` adds Top and Front. `debug` exposes engine JSON, Diagnostics,
per-view frames, editor command receipts and Restart CAD outside blank
mode. `uncached` is read on view mount and passed to the renderer
independently of `debug`. [Display settings](../../crates/studio/src/views.rs)
can restore `localStorage["studio.display.1"]` for resolution, MSAA, budget
and lighting. Fresh appearance is Classic, scale 1, MSAA off and 320 MiB.
Theme, clipping and experimental directional shadows are outside this key.

## What read-only means

Without `parts`, a `solid-part` still opens from a direct link, Generator,
Create, Open JSON, a project or extraction. The Parameters panel says
**“Read-only preview. Use cad solid to edit and reopen the saved Design.”**
There is no solid parameter form, New Part, operation search, history,
inspector, solid undo/redo, Measure tool or New assembly from snapshot.
The ordinary preview, view controls, selection, visibility, size readout,
design JSON download, project actions, Prepare and export remain. Export
and Prepare still require an accepted current build and applicable
manufacturing checks. This gate concerns editing solid construction.

In the [assembly inspector](../../crates/studio/src/assembly.rs),
`Edit component` separately checks `query().has("parts")` for a solid
snapshot. The snapshot can still be downloaded, placed, copied or made
independent. Project actions can insert or replace from eligible live
solid documents and extract a separate copy. **Extract editable copy**
requires a project, and the extracted solid opens read-only without the
flag. With `parts`, the solid workspace and in-context edit control are
available subject to draft, readiness and view restrictions.

## Navigation, imports and history

- **Standalone:** [Desk](../../crates/studio/src/projects.rs) remembers at
  most one valid nondefault design per generator in memory. Selecting a
  generator resumes its slot. Create and [Open JSON](../../crates/studio/src/files.rs)
  start explicitly: an unfinished input prompts for discard; replacing a
  different edited design prompts separately, including a parked
  destination. New Part has its own replacement prompt. Projects offers
  downloads for parked slots; a new project includes only the current
  design. Reload clears this map. The unload warning covers unsaved or
  writing projects, drafts, invalid inputs, edited standalone designs and
  parked slots. Prepare adds a separate warning for a changed plan.
- **Open JSON:** designs up to 1 MiB undergo raw preflight, parse, number
  normalization and validation; assembly v1 is migrated to v2, including
  scalar Z rotation → `[0,0,Z]`. Unsupported versions report the first
  diagnostic and leave the accepted design available. Import tickets
  suppress superseded file reads. In a project a generator choice or
  design import adds and activates a new document. Local embedded STEP
  imports require consent. The assembly STEP reference file path has its
  own 256 KiB limit.
- **Projects:** Import project validates the entire project (9 MiB limit,
  including inactive and trashed documents), requests local storage
  consent, assigns a new project ID and saves. Open in session also assigns
  a new ID, stays in memory and leaves the URL unchanged. Previous save
  opens a separate session copy. Activating a document reopens its design
  with a fresh worker ticket and resets editor history and selection.
  [IndexedDB](../../crates/studio/src/store.js) `part-studio` v1 stores
  `projects` (body, revision, previous distinct body) and `index` (names
  and `last`). A write checks the previous body and revision in one
  transaction. Reopening unchanged data updates `last` without rotating
  recovery. See [recovery](../m4.5/recovery.md).
- **Browser history:** `project_route()` uses `history.replaceState(null,
  "", url)` on local installation, including restore, and on creating a
  local project through Save plan. It removes all `model` and `new` keys,
  retaining the other parameters and fragment. URLSearchParams can rewrite
  bare flags as `parts=` or `debug=`. This happens before confirmation of
  the storage write. There is no project ID in the URL. No `pushState` or
  `popstate` router tracks tab switches, design imports, project document
  changes, theme, Prepare or editor undo. Back/Forward traverse actual
  browser entries. On a fresh load, restore follows the current `last`
  record for that origin/profile. A URL alone cannot recover a session.

## Status and keyboard contracts

| Surface | Messages and meaning |
|---|---|
| `#save-status` | `Session only`, `Storage unavailable · session only`, `Unsaved`, `Saving…`, `Saved locally`, `Removing local data` or `<error> · unsaved` (e.g. `Conflict`, `Quota exceeded`). Invalid forms or pending assembly/layout input prefix `Invalid or unfinished draft · `. Part drafts have a separate build status. Only a completed local transaction advances the saved head. |
| `footer output` | [Scheduler](../../crates/cad-runtime/src/lib.rs): `CAD idle`, `Starting CAD for rN`, `Building rN`, `Ready · rN`, `Unapplied edits · showing rN`, `Exporting rN`, `Invalid rN · Check design parameters`, `Modeling error rN: … · Edit inputs or restart CAD`, or `… · Restart CAD to retry rN`. A retained preview can append ` · last valid rM`. |
| Solid workspace | Blank: `New part · nothing saved yet`. Otherwise `Build: ` plus status. Modeling rejection becomes `Build failed · showing last valid rM · see Inspector` or `Build failed · no preview · see Inspector`. Inspector reports `Created …`, `Updated: …` or `Changes applied` with its model revision. |
| Standalone feedback | `Previous design kept in this tab`, `Reopened from this tab`, `Design JSON download started`. These do not imply a local save. |
| [Prepare](../../crates/studio/src/prepare.rs) | `Measuring manufacturing geometry · …` while awaiting stock. `Standalone · unsaved` or project status, with ` · Plan edited` when dirty. `Plan committed to project` can still be session only. |

- In [main](../../crates/studio/src/main.rs), unmodified `/` opens operation
  search while modeling without a draft, outside input/select/textarea.
  Ctrl/⌘ Z and Shift+Ctrl/⌘ Z invoke solid undo/redo outside input/textarea
  when neither blank nor drafting. Native text undo stays available.
  Escape cancels the active part draft/chooser or assembly/layout action
  and closes Create. [Inspector](../../crates/studio/src/part.rs) Enter
  submits a draft from a non-checkbox input. These handlers skip composition.
- The Projects document listener handles unconsumed Ctrl/⌘ S only with an
  active project: save local changes or download a session backup. Prepare
  has its own Ctrl/⌘ S and Ctrl/⌘ (Shift+)Z for plan save and history when
  free. Escape cancels a draft/drag. On a selected, unlocked, included bed
  copy arrows move 1 mm and lowercase `r` turns it.
- [Grid](../../crates/studio/src/assembly/grid.rs) arrows step one cell,
  `r`/`R` rotates and Escape clears the gesture. [Live numeric forms](../../crates/dioxus-parameters/src/live.rs)
  step and clamp with Up/Down; [placement](../../crates/dioxus-parameters/src/placement.rs)
  handles Escape. Focused viewport canvases (`dioxus-viewport` 0.1.0,
  `src/web.rs`) use arrows to orbit, Shift+arrows to pan, `+`/`=` and `-`
  to zoom, F to fit, Home to reset orientation and Escape to stop.

## Worker path

[studio.html](../../web/studio.html) loads `./studio.js` and `./app.css`.
[cad-runtime/web](../../crates/cad-runtime/src/web.rs) starts a module
worker at `./engine-worker.js` on the first valid generation. At `/studio/`
this resolves to `/studio/engine-worker.js`, copied by
[ui.sh](../../scripts/ui.sh). Its [protocol 1 startup](../../web/engine-worker.js)
checks the UI, imports `../cad/cad_worker.js`, initializes
`/cad/cad_worker_bg.wasm` and checks the WASM protocol before the smoke
probe. [worker.sh](../../scripts/worker.sh) supplies those bindings and
WASM. A mismatch advises “Reload the page or update the UI and CAD worker
together.” Draft/fine inspection can use another display-only worker at
the same URL. The route checks expect zero workers at cold blank startup
and one at ordinary ready states with no display trial.
