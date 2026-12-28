# Part Studio workspace review

The December 28 review covered the two applications at `bcf9223`.
The finding numbers below refer to that review. The changes retain the
independently installable apps, local projects, editable JSON and CLI.
Solid editing remains a private evaluation behind `?parts`.

## Try a revision

1. In Customizer choose **Flat washer**, save it locally and open **Prepare**.
   Set quantity to six, arrange the copies and save the plan.
2. Return to Design and change the bore. In Prepare, review the six
   placements that will reset. Reconcile, arrange and inspect the active
   plate before downloading. The saved design, unsaved plan and downloaded
   file each have their own status.
3. Use **Projects** to duplicate the document. Change one dimension in
   the variant. Compare the source with the variant. **Compare wireframes**
   uses a common scale and world origin. Top, front and right projections
   include hidden edges. The numeric comparison remains available if a
   mesh cannot be projected within the display limits.
4. In CAD Studio start a new part. Sketch a rectangle, choose a horizontal
   distance, select its endpoints and enter `width = 30mm`. Create the
   dimension and add the constraint. Finish the sketch and extrude it.
   Search for **drill** to cut the stock. Check the stock thickness, entry
   face and tool position before applying.

## Finding register

| Findings | Implementation and checks |
|---|---|
| F1, F19, F58 | Studio checks the exact proposed design before publishing it. A failed cut retains the editable draft and accepted revision. Self-subtraction is blocked in the editor and command layer. Recovery includes the previous local save. `revision-ui.mjs` reloads after a rejected cut; `profile-faults9.mjs` exercises interrupted validation. |
| F2, F33 | Studio keeps a new-part entry when previewing another generator. A saved project can reopen in its editor. An independent copy uses a one-shot transfer; saving clears transfer flags. `revision-ui.mjs` checks both routes and reload. |
| F3, F4 | Output and construction actions are explicit. Draft previews report approximate bounds. Shared edits show affected axes and derived values. `studio-ux.mjs` checks local edits, and `revision-ui.mjs` verifies the rotated root. |
| F5, F6, F10, F23, F24 | Rectangles infer four removable constraints. Solved coordinates drive staged geometry, profile compatibility and extrusion. Sketch accepts inline drivers and selects a sole eligible profile. `profiles9.mjs`, `revolve9.mjs` and `revision-ui.mjs` exercise these paths. |
| F7, F9, F14, F16 | Hole aliases open the cutting form. Known stock supplies thickness. Unavailable tools explain prerequisites. Dimension and cutter guidance identify how to repair the input. |
| F8, F35, F46 | The enclosure section checks a centred rectangular envelope against walls, corners, posts, lip and lid. Gridfinity compares nominal dimensions with usable bed dimensions. Preview and mesh bounds are identified separately. `generators` tests and `revision-ui.mjs` cover interference. |
| F11, F20, F31, F42 | First visit requires component selection. Escape clears search, reopening focuses it, and Ctrl/Cmd+S opens the appropriate save flow. `revision-ui.mjs` and `studio-ux.mjs` cover entry and saving. |
| F12, F17, F25, F34 | Prepare identifies the source, distinguishes plan and design persistence, suggests an editable project name, and exposes recovery in place. `plan-conflict7.mjs` and `late-stock7.mjs` check conflicts, quotas and delayed completions. |
| F13, F26, F37, F39, F53 | Short landscape windows release sticky Inspector controls. Bed zoom preserves the selected copy. Phone navigation resets scroll and keeps the plate action reachable. History reserves focus space. Projects has a 44 px phone target. |
| F15, F21 | First stock has dimension readings and proportional Box and Cylinder previews. Gridfinity separates selected-bin controls, plate dimensions and inventory. `workspace-ui.mjs` captures small-screen layouts; `plates8.mjs` revises one bin. |
| F18, F38 | Batch quantity and reviewed transfer preserve matching copy IDs. Changed geometry clears position, rotation and locks. Ambiguous source matches and coupons get conservative handling. `washers8.mjs`, `plates8.mjs`, `profile-prepare9.mjs` and `cad-prepare` tests check the results. |
| F22, F29, F44, F45 | Build numbers are distinct from document revisions. Prepared files include source and plate identity, direct exports identify the document or standalone build, and private backups include an ID and time. See `download-names.mjs`. |
| F27, F28, F32, F49 | Drawer order follows current work first. The header retains project identity. Count labels distinguish singular and plural. Variants offer numerical differences and aligned views. `variants8.mjs` and `variant-faults8.mjs` cover persistence and recovery. |
| F30, F48, F52, F54, F55 | A single part at its local origin omits redundant export scope. Moving or rotating an occurrence retains the world and local choices. Prepare places a slicer check by the download, names the file on dispatch, and keeps copy counts and gap units readable. A dispatch message cannot confirm that a browser finished writing a file. |
| F36, F56, F57 | Warning text uses a paired foreground and background. History and operation controls share alignment. `workspace-ui.mjs` covers both themes. |
| F40, F41, F47, F51 | History reports filter matches, links consumers and can isolate the active output history. Selecting accepted geometry opens the output. Box, Rounded Box and Cylinder expose direct dimensions. Studio warns near the part limits and checks the proposed feature and parameter counts before applying a combined tool. |
| F43, F50 | Static startup feedback and retry precede the WASM app. Builds emit deterministic gzip sidecars. [Installation and recovery](separation.md) describes the routes, limits and Caddy setup. |

## Reproduce the main checks

After building the [apps and worker](separation.md#build-and-serve), use
the repository's Playwright dependencies and a Chromium executable in
`CHROME`. Run from the repository root:

```sh
SOFTWARE=1 node scripts/revision-ui.mjs
SOFTWARE=1 node scripts/studio-ux.mjs
SOFTWARE=1 node scripts/workspace-ui.mjs out/workspace
SOFTWARE=1 node scripts/routes7.mjs
SOFTWARE=1 CAD=target/release/cad node scripts/isolated7.mjs out/isolated
SOFTWARE=1 node scripts/plan-history7.mjs out/plan-history
SOFTWARE=1 node scripts/plan-conflict7.mjs out/plan-conflict
SOFTWARE=1 node scripts/late-stock7.mjs out/late-stock
```

For isolated manufacturing checks, set `DIST` to a directory containing
only `cad/` and `customizer/`. Run `scripts/washers8.mjs` and
`scripts/plates8.mjs` with Node, each with a fresh output directory.
Use `scripts/verify_plates8.py` with the matching CLI in `CAD`, OCP and
lib3mf to replay the downloads and check geometry, placements and stale
source rejection.

## Verification notes

The checks covered 278 native tests, 36 Chromium route cases and 13
isolated installation cases. Each application also passed the desktop
and narrow inspection checks against its own worker, with the other
application absent. Browser checks used Chromium 157 on Linux.

For the preview budget, run `profiles9.mjs` and `revolve9.mjs` one at
a time with `DIST=dist` and
`CAD=target/release/cad`. Each needs a fresh output directory. In isolated
runs the median plate and bushing edits took 151 and 192 ms respectively.
With other browser suites running, the same measurements reached 349 and
448 ms, exceeding the 250 ms budget.

Independent readers checked eight STEP groups and six 3MF groups
for 80 and 100 mm plates, plus four revolved bushings. The washer and
Gridfinity replay also checked saved quantities, poses and stale sources.
Phone checks used emulated viewports: the active plate download could be
tapped without scrolling at heights of 640, 667 and 844 CSS pixels.
At 1280 × 720, the history filter obscured none of the 46 focused row
centres tested. Warning contrast measured 8.06:1 in both themes.

The compressed WASM totals for each app with its worker were 10.6 MB
for Customizer and 10.8 MB for Studio, down from 34.9 and 35.5 MB. Caddy
served gzip with `application/wasm`, and matching ETags returned HTTP 304.
Simulating 20 Mbit/s per WASM response gave about 4.9 seconds until Prepare
was enabled with gzip and about 14.7 seconds without it. Actual startup
depends on the device, caching and network.

## Limits

The geometry click selects the accepted output. A picked triangle alone
cannot identify every upstream operation. Use output history and numeric
inputs for composite shapes. Wireframes are a visual aid, with a limit of
20,000 segments per scene and a 100,000-triangle allowance for deriving
missing edges. Enclosure checks assume centred hardware on the floor;
include connector and stand-off space yourself. Inspect orientation,
keepouts and brim clearance in the intended slicer, and test close fits
on the intended printer.
