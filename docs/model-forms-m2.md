# Native parameter preview (M2)

Run `ENGINE=podman just model-forms-m2` with the checkout's pinned tools
and OCCT archives. Docker is the default engine. Set `CHROME` to a local
Chromium executable to skip the Playwright download. The recipe runs the
native binding and geometry tests, builds the isolated Customizer example
and CAD worker, and checks them together in Chromium. Each run writes
`runtime/previews.json` and `runtime/plate.png` under a fresh
`out/model-forms-m2.*` directory.

Serve `python3 -m http.server 8080 --bind 127.0.0.1 --directory dist` and
open <http://127.0.0.1:8080/model-forms-m2/>. Change **Plate width** from
80 to 100 mm. Try `-`, `0`, `12`, then `90`. The first three edits leave
the last valid plate visible. **Reset** restores the original values in
the same form. **Reopen original** replaces the entire editing session.

## What crosses each boundary

1. `cad_documents::solid_inputs::SolidInputs::new` opens a native
   `solid-part` v2 `Design` and takes ordered (public field, native ID)
   pairs. The adapter builds a [runtime form descriptor](model-forms-m1.md)
   from the selected parameters. The bindings stay with the validated
   source. Each field targets a distinct positive literal length in mm.
   The example publishes `width`, `height`, `thickness → depth` and
   `diameter → dia`. The `y` literal stays private and `x` remains a formula.
2. The host submits complete, valid `Draft.values` once per `Draft.id`.
   `evaluate` converts numbers to native binary64 lengths and constructs
   sparse overrides relative to source defaults. It applies one batch to a
   fresh clone of the original `cad_solid::Session`. This preserves sketch
   seeds, expressions, IDs and the native editor's direction checks.
   Returning to a default removes its override.
3. Only the resulting native `Design` goes to `CadEngine::display`.
   The existing scheduler checks worker tickets, configuration and scene
   revision. The host displays derived readings alongside their accepted
   scene. Invalid drafts supersede outstanding work and keep that scene.
   Reopening clears the display and installs a fresh `FormModel` even
   though the descriptor identity stays the same.
4. `SolidInputs::project` maps parameter paths by ID. For downstream
   errors it compares the draft with the last accepted values (initially
   the defaults) and follows the native dependency graph. A unique changed
   dependency gets the finding; ambiguous and unknown paths go to the
   form summary. The host tags findings with the submitting draft ID.

## Geometry check

For `examples/sketch/mount.json`, the browser test checks the accepted
configuration, viewport frame and rendered surface. With `?debug` it also
measures the bore from mesh vertices at the fixed 15 mm vertical center
and checks every rim vertex against the expected radius.

| Plate width | Bore center U | Right edge offset | Volume |
| ---: | ---: | ---: | ---: |
| 80 mm | 68 mm | 12 mm | 23,698.407 mm³ |
| 100 mm | 88 mm | 12 mm | 29,698.407 mm³ |

The test holds a real preview reply across a reopen. It injects worker
diagnostics separately to check field attribution and late-error handling.
The branch and clearance errors come from real native validation.

This example uses one embedded fixture and a display-only worker. It adds
no export, file format, persistence, portable package loader or µcad
execution. The kernel-free forms demo and normal app entry points are
unchanged.
