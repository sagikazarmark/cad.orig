# Part Studio workspace review

The latest December 30 review covered both applications at `6cea445`.
Earlier reviews have separate registers below. Both apps
remain independently installable and support local projects, editable JSON
and the CLI. Solid editing remains a private evaluation behind `?parts`.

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

## December 30 · `6cea445` · sixth review

The original design review scored 26/40 and recorded 12 major, 18 minor
and one polish finding. The technical audit during implementation scored
16/20 (3 each for accessibility, performance, theming and responsive
design, 4 for implementation integrity). These scores measure different
things. The audit caught an 81 px focus shift in the phone palette. The
final layout moves the palette on explicit expansion or filtering.

| Findings | Changes and checks |
|---|---|
| F16 | Browser review and CLI `prepare arrange --review` transfer quantities by the same occurrence and definition rules. Changed parts lose obsolete poses and locks. The CLI reports included counts and refuses to discard copies unless `--reset-changed` is explicit. |
| F17, F18, F22, F23 | Partial measurements block saving and backup. Complete them in Prepare, or clear them in Design. Opening matching geometry retains the standalone enclosure under Projects. Private recovery requires a complete envelope and confirmation. Geometry JSON omits hardware. |
| F19 | A private copy checks the stored revision and contents. Save or discard pending hardware first. A stale tab identifies the version and hardware it would copy and offers a route to the latest save. |
| F20, F21 | `cad generate` reports assembly fit and the XYZ print extents. A conflicting export requires prototype acknowledgment except for GLB-only viewing. Bundle geometry and plate ZIP members retain the fit marker. Direct manifests distinguish a single mesh from an unarranged row. |
| F24, F26, F28 | Copies with unplaced demand say that quantities were saved. Duplicate titles have short document identifiers, also used in project design JSON filenames. |
| F25, F29, F30 | Direct files retain the complete part ID. Export names hidden production instances. Whole-design ZIP and Prepare show the number of production pieces independently of the Geometry selection. |
| F27, F31 | Project snapshots show thickness where available, source identifier and revision. Labels leave room for these details within 64 characters. Edit the new instance name during placement. |
| F1, F4, F5, F7 | Search matches the displayed commands and individual words. The first drill on an XY extrusion uses its solved profile centre. Inspect the target, direction, recess, footprint and temporary cut before accepting the reader requirement. Apply still checks the subtraction. |
| F2, F3, F12, F14, F15 | The mobile palette brings the first actions into view. The draft status has its own row. Drag the 44 px handle vertically, or tap to toggle heights. Go to Apply returns from an enlarged view. Review dimensions centres the field in the scrolling pane. |
| F6, F8, F9, F11 | Prepare puts download controls before placement fields in reading order. Tab from Arrange all reaches a shortcut when ready. The primary action changes with placement status. Prototype labels, piece counts and slicer advice appear beside Download. Expand the receipt to see the filename. |
| F10, F13 | The first extrusion shows proportions, direction and the dashed sketch plane. The selected profile's dimensions appear below the selector. |

### File checks

Use a matching `dist`, worker and release CLI. Run with Node, Chromium
and an OCP-enabled Python. Set `CHROME` to the browser executable if
needed. The browser suite uses an ephemeral loopback server and a fresh
browser context for each scenario.

```sh
SOFTWARE=1 node scripts/checked-output.mjs out/sixth
CAD=target/release/cad python3 scripts/verify_checked_output.py out/sixth
python3 scripts/native55.py out/sixth-plans
SOFTWARE=1 node scripts/routes7.mjs
SOFTWARE=1 CAD=target/release/cad node scripts/isolated7.mjs out/sixth-isolated
```

The browser and CLI each produced six distinct, matching 3MF placements
with a 7.4 mm bore after revising and duplicating the washer. The explicit
reset produced one. The nine-instance assembly had eight production
items and a 5,876.78 mm³ overlap. The CLI refused the raw print export
without acknowledgment. Its marked 3MF measured 490.995 × 30 × 4 mm
after applying the build transforms. Open Cascade confirmed a centred
Ø4 mm through-hole in the default 20 × 10 × 6 mm extrusion.

The 25 browser scenarios include touch input at 360 × 640 and 390 × 844,
keyboard navigation from Arrange all to Download, two-tab hardware
changes, private recovery, and a long snapshot title. On both phone sizes,
a 100 px downward drag enlarged the preview. The next tap returned to
the compatibility checkbox and Apply and Cancel together. The enclosure
correction exposed both the Width label and the field.

The native release run passed 393 tests across 11 packages, plus 21 in
the Studio library. The wide and narrow keyboard replays each matched
14 CLI states. The geometry reader checked the browser files and CLI
outputs for all 28 states.
All 36 routing cases and 13 isolated installation cases passed. Both isolated apps also
passed `inspect8.mjs` at desktop and phone sizes.
The four-route scans at 1440 × 900 and 360 × 640 returned no findings.

These are nominal geometry and browser checks. Physical phones, hardware
keyboards, screen readers, other engines, slicers and printed tolerances
remain outside this run.

## December 30 · `18466ea` · fifth review

The original design review scored 26/40 and recorded nine major, 20
moderate and four minor findings. The numbers below refer to that review.
The separate technical audit of the redesign scored **16/20**: accessibility,
performance, theming and responsive design each scored 3/4, and implementation
integrity scored 4/4. Eight rendered Chromium scans found no flagged alignment
or optical issues across 244 and 86 comparisons respectively. The handoff
instructions now wrap without a single-word last line at 1440×900, and the
header controls change state without a low-contrast transition.

| Findings | Changes and checks |
|---|---|
| F1–F3, F13 | Drill consent, shared dimension changes and affected features appear with Apply. The actions scroll with the form. Review jumps there on a phone. An unresolved shared field reveals both scope choices. Enter takes an edit with listed effects to review before commitment. |
| F4, F7 | History restores the selected operation, with a separate shortcut to Add operation. Show tree closes the operation palette and clears its search. |
| F5, F25, F26 | A plan view locates the first entry on supported stock envelopes. Boundary errors link back to X and Y. Changing drill end or recess preserves inactive draft expressions. Editing an applied hole matches existing parameter bindings by field name. The kernel checks the resulting cut. |
| F6, F11 | Prepare distinguishes previous placements and current matches. On compact screens the Export tab gives the whole warning and download room. Show bed restores the overview. |
| F8–F10, F29, F32 | Start a new part takes priority on the sample. Read-only inspection has Measure and nominal enclosure dimensions. Approximate preview bounds expand on request. Whole-design export names hidden parts and explains how to select only one. At 1440×900 the enclosure STEP button fits in the initial inspector. |
| F12, F15, F30 | Projects stays labelled. The project name is available on the control and in the drawer. Variant, project and recovery actions are grouped separately. A conflicting tab offers a rescue backup and reports paused autosave. |
| F14, F31, F33 | A washer validation link leads to one full remedy. Export changes foreground and background together. Search and results controls share a centre line. |
| F16, F17 | Browser file names carry a 16-digit hexadecimal design fingerprint and, for washers, the bore. The same design in a standalone tab and a project produces the same fingerprint. Conflicted or unverifiable saved revisions include `unverified`. |
| F18, F19, F21, F22 | Parked enclosures retain their hardware even at default geometry. Unsaved measurements trigger the leave guard. Saved and draft checks are distinguished, with controls to keep, restore or clear them. Missing dimensions cannot suppress a known collision. |
| F20, F27, F28 | A private document copy transfers just the current design, saved hardware, printer and demand into a new session. Variants can also carry quantities. Positions and locks reset. Geometry-only handoffs identify what is omitted. Comparison shows hardware, fit, planned and placed counts alongside design changes. |
| F23, F24 | Assembly fit and bed placement are independent. Up to eight instances are checked automatically. For larger assemblies, request all pairs in either Export or Prepare. The CLI checks all pairs. Known conflicts and unchecked results require distinct prototype acknowledgments and filename suffixes. |

### Reproduce the manufacturing checks

Build the worker, both release apps and the release CLI. Run the following
with Chromium in `CHROME` and OCP available to Python:

```sh
SOFTWARE=1 node scripts/checked-output.mjs out/checked
CAD=target/release/cad python3 scripts/verify_checked_output.py out/checked
SOFTWARE=1 node scripts/manufacture-ui.mjs out/manufacture
python3 scripts/verify_manufacture.py out/manufacture
```

- The competing r2 downloads measured Ø6.2 and Ø7.4 mm, with volumes
  165.81326 and 140.17786 mm³. Only the conflicted copy was marked `unverified`.
- On a 5 mm plate, the restored blind hole ends at Z 1.5 mm. The Ø7 mm
  counterbore spans Z 3.8–5 mm. Conversion to through cuts to Z 0, and
  removing the recess leaves a single Ø4 mm through bore.
- The eight- and nine-instance assemblies have the same 5,876.78 mm³
  overlap. The ninth instance changes the automatic result to unchecked;
  requesting all pairs in either Export or Prepare finds the overlap.
  The CLI also detects it and refuses to write the plate ZIP with
  `--accept-unchecked-fit`. The 3MF files contain seven and eight production
  items respectively, excluding the reference.
- A 95 mm board exceeds the 91.2 mm interior. A 105 × 60 mm board with
  missing height also conflicts. For a smaller board with missing height
  the result is unchecked. The CLI rejects the saved conflict even when
  unchecked fit and recentering have been accepted.

### Keyboard and file parity

The wide and narrow keyboard tours produced the same 14 states each. Both
reviewed the four features affected by a width edit, expanded the dependent
dimensions and repaired or cancelled rejected intersections. The CLI replayed
both tours, and independent readers checked STEP, STL and 3MF for each state.
The reader requires OCP and lib3mf.

```sh
SOFTWARE=1 node scripts/editor62.mjs out/keyboard/wide wide
SOFTWARE=1 node scripts/editor62.mjs out/keyboard/narrow narrow
python3 scripts/replay62.py out/keyboard
python3 scripts/read62.py out/keyboard
```

The measurements above describe nominal geometry and exported files. Slicer
import and printed tolerances remain unverified. Device checks still include
cold loading on a slower phone and selecting small footprints at full-bed
scale. Use the list and **Zoom to copy** for small parts. Screen readers,
hardware keyboards and other browser engines remain untested in this pass.

## December 30 · `841d44d` · fourth review

The review recorded 18 major, 31 moderate and five minor findings. The
following register covers all 54. The original 22/40 is the design assessment
of the reviewed commit. The technical audit scored the revised implementation
16/20: 3/4 each for accessibility, performance, theming and responsive design,
and 4/4 for implementation integrity.

| Findings | Changes and checks |
|---|---|
| F1, F2, F12, F50 | The first plan save offers to keep complete measurements. Save and backup prompt for changed measurements. Incomplete edits stay visible with a discard action. Enclosure guidance leads to the relevant field. Both apps show hardware conflicts independently of bed placement. A conflicting manufacturing download requires prototype confirmation and gets `-fit-override`. |
| F3, F7, F51 | Project snapshots preserve configured dimensions. Standard components have a separate list. Adding or duplicating previews the proposed position in amber and requires confirmation. The browser checks up to eight instances. For larger assemblies or inconclusive pairs, run `cad interference DESIGN.json`. |
| F4, F5, F9, F25 | Choose the top or bottom XY face. Position and size come first; construction settings expose the stock reference and offsets. Misses explain how to move or centre the hole. The editor identifies reader compatibility and the original JSON backup. Apply returns to the drill. |
| F39, F40, F41 | At subtraction, the kernel checks the shaft footprint through the declared stock interval and the volume removed, including the recess. A through cut must clear the bore. Use a cylinder for an intentional edge notch. These checks apply at that history step. Later operations may change the result. |
| F42, F43 | History searches grouped labels and member names. Group commands act on the cut. Expanding Construction allows individual feature edits. The browser test restores the first group as output after a second cut and checks the downloaded STEP. |
| F6, F13, F15, F16, F32 | Draft status identifies the visible preview and applied build. Unsafe actions look disabled; theme remains available. Bare length literals use mm. Shared and local controls show the selected scope, recalculate counts and consolidate repeated changes. |
| F8, F20, F29, F36 | Initial preview height is 35dvh for solid editing and 28dvh for configuration, subject to manual adjustment. Measurement expands the view and accepts numeric points. Zoom follows the selected bed copy. |
| F10, F26, F27, F37, F38 | The first visit has a library title, short search hint, plural matching and open/recover options. Saving requires a chosen design. Studio identifies the sample cube and groups New, Open and Edit choices. |
| F11, F17, F18, F34, F35, F53 | Direct output names the artifact and scope. The saved plan shows count, revision and any placement review. Prepare groups secondary tools, keeps the desktop plate action stationary and uses readable part and instance names. |
| F14, F23 | Invalid numeric fields report the allowed bound. Gridfinity space errors stay beside Add. Import errors remain available at workspace level. |
| F19, F21, F22, F24, F28, F31, F33 | The phone header compacts file commands. History precedes the full command list. Draft actions stay together. The workbench accepts initial shortcuts, keeps collapsed panes and reveals hidden fields for dimension edits. Counts use singular and plural forms. |
| F30, F46, F52 | Documents and comparisons precede storage controls. Copies get distinct names. Capacity includes trash. A compact session copy drops trash and links to removed sources while retaining the original saved project. |
| F44, F45, F54 | Direct exports, coupon ZIPs and prepared downloads recheck the saved source. Project output names include project ID, document ID and document revision. Standalone build numbers are labelled separately. |
| F47, F48, F49 | IndexedDB stores navigation in `selected` separately from the project body. Switching preserves the previous save and the write token. Other document edits still protect against conflicting writes. A pending configuration stays out of project backups until its preview succeeds. |

### Verification

Run `node scripts/checked-output.mjs RESULTS` and
`python scripts/verify_checked_output.py RESULTS` with an OCP installation.
Use `manufacture-ui.mjs` and `verify_manufacture.py` with a separate directory
for complete sets and the taller plate. The release browser and independent
file checks established:

- The blind Ø4 mm shaft spans Z 1–5 mm in a 5 mm plate. Restoring that group
  reproduced the same 5,949.73452 mm³ plate. The second hole had an Ø8 mm
  counterbore at Z 3–5 mm and an Ø4 mm shaft at Z 0–3 mm.
- Two linked Ø4 mm shafts went through 10 mm stock. The 3MF jobs contained
  one and six washer placements and four enclosure placements after a spare
  override. The acknowledged fit-conflict file contained both case pieces.
- Two project copies produced different STEP names and volumes for Ø6.6 and
  Ø7.7 mm bores. Both stale tabs prompted before sending a coupon ZIP. The
  current ZIP contained the Ø3.8 mm bore.
- The default duplicated mounting plate moved to X 77 mm. At X 20 mm the
  preview reported 5,876.78 mm³ of overlap. All six production pairs in the
  exported STEP were clear at the proposed position. The CLI checked ten
  pairs including the reference ring.

The kernel-enabled native suite passed 400 tests. Chromium passed 36 route
cases and 13 isolated installation cases. Browser checks included emulated
phone and tablet sizes, both themes, keyboard paths and synthetic touch
resize, cancellation and dragging. The changed-source detector and six
rendered scans were clear. Alignment and optical checks reported no findings
in 203 and 64 comparisons respectively.

Physical phones and keyboards, screen readers, other browser engines,
slicer import and printed tolerances remain unverified. A clear fit check
only covers the modelled obstructions. Keep backups before testing new
readers or changing the output of a part.

The audit left three follow-ups: measure cold loading on a slower phone
(3.5–3.7 MiB per compressed UI plus the 6.8 MiB worker), test targeting
very small copies on a physical screen, and consolidate repeated accent
colors in the document bar and printer bed. Use the copy list or zoom
when a footprint is too small to select at full-bed scale.

## December 30 · `7c6ccf6`

| Findings | Changes and checks |
|---|---|
| F25 | A second drill can follow stock height through a subtraction, edge finish or pocket. At subtraction the kernel checks through tools against the actual stock, including moved and patterned tools. For uncertain extents it intersects the remaining body with the full bore. The tool section describes assumed stock. A native test rejects a short cutter; the browser test grows a twice-drilled plate from 5 to 10 mm. |
| F2, F23, F26 | A quantity stays pending across Tab. Set or cancel it before arranging, saving or downloading. Submission retains the control and reports the count. Include restores the same copy unplaced; deletion is separate. Even a single-plate download waits for every included copy to have a plate. |
| F19–F21, F29–F31 | Complete sets change all source occurrences together. Use **Selected part only** for a spare. Review separates excluded copies from placements to reset. Prepare distinguishes saved plans, rectangle checks and download dispatch. Receipts mark previous layouts; filenames include count, layout fingerprint and plate. Check clearances and any recentering in the slicer. |
| F27, F28 | A storage comparison on focus, change notification and before output detects a replaced local record. A stale tab can keep its snapshot, reload or explicitly export the displayed revision. Saved handoffs request a specific document and revision, with a choice when the saved project has moved on. `manufacture-ui.mjs` exercises two tabs and a third tab opening a variant. |
| F1, F5, F12, F32 | Invalid dimensions pause the fit check. Hardware measurements survive corrections and presets; **Undo preset** restores the preceding configuration. The pinned fit result returns to the hardware inputs. Opting in stores the envelope on an enclosure document and its duplicates in project v3. Design JSON excludes it. |
| F3, F9–F11, F18 | Enter opens a unique library match. Browser titles identify work and app. **Save & projects** puts current work before storage and recovery. Ctrl/Cmd+S focuses the project name and Escape returns to the invoking field. A standalone editable copy and a saved project use separate routes. |
| F4, F6, F15, F16, F24 | The drill form brings required consent into view. Grouped drills expose position and diameter, with the original IDs under **Construction**. Filtering still searches individual features. Shared edits show linked values together and distinguish dimension and feature counts. The command palette is separate from history. Field labels are distinct from formula names. |
| F17, F33 | Open contours mark their ends. Joining a pair with a line is undoable. Solved profiles report operation requirements, including the XZ plane, construction axis and compiler checks for Revolve. |
| F7, F8, F22, F34 | Assembly forks show provenance and a return route at the top of the editor. Prepare is the print-layout entry. Direct export guidance distinguishes editable files from manufacturing files; preview and print mesh bounds identify the source of dimensional approximations. |
| F13, F14, F35–F37 | Compact phone views keep the first enclosure field reachable and move cube dimensions below the model. The enclosure section has inset text, library descriptions wrap together and orientation captions use the standard note size. |

### Checks for this pass

The technical audit of the first build scored 15/20. The subsequent polish
pass blocked output with included but unplaced copies, increased the hardware
and Advanced disclosure targets, reduced the initial enclosure height and
gave the bed and copies theme-specific colours. The first enclosure input
passed centre hit tests at 320 × 640, 360 × 640, 375 × 667, 390 × 844 and
1280 × 720 CSS pixels. These were Chromium checks with emulated viewports.

The native run covered 374 tests, including the Studio library. The Studio
binary is browser-only. Chromium passed 36 route cases and 13 isolated
installation cases. Independent CLI, OCP and lib3mf checks replayed the
washer and Gridfinity plates, enclosure variants and recovery backups.
The delayed-preview tests checked that save actions stay unavailable until
the current configuration is ready, including after cancellation and document
replacement. Repeated document switches checked keyboard focus, validation
and display worker teardown, event listeners and undo history.
The plate and bushing edit medians in separate runs were 150 and 194 ms
against a 250 ms budget. Readers also checked eight profile STEP groups,
six profile 3MF groups and four revolved bushings.

The CLI rejected the original short cutter with `build.through`. OCP read
the replacement STEP as two Ø4 mm bores spanning Z = 0 to 10 mm. The
download and a CLI rebuild from its design JSON both measured 11,748.673 mm³,
matching the plate volume less two cylinders. The prepared files contained
one washer, six washers, and two bases plus two lids respectively. After
reducing six to two and restoring copy 4, the saved plan contained included
IDs 1, 2 and 4, with 4 awaiting placement.

The two-tab test cancelled a stale plate download and explicitly allowed
a direct manifest download from the same older tab. The latter identified
r1 and contained its 5.4 mm bore. The saved project retained the 6.6 mm
bore at r2. The handoff test then opened the requested document after
another tab made a different variant active.

## December 28 · `bcf9223`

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
SOFTWARE=1 node scripts/manufacture-ui.mjs out/manufacture
python3 scripts/verify_manufacture.py out/manufacture
target/release/cad project validate out/manufacture/case.json
target/release/cad validate out/manufacture/taller.json
SOFTWARE=1 node scripts/revision-ui.mjs
SOFTWARE=1 node scripts/studio-ux.mjs
SOFTWARE=1 node scripts/workspace-ui.mjs out/workspace
DIST=dist SOFTWARE=1 node scripts/cancel8.mjs out/cancel
SOFTWARE=1 node scripts/switch7.mjs out/switch
SOFTWARE=1 node scripts/routes7.mjs
SOFTWARE=1 CAD=target/release/cad node scripts/isolated7.mjs out/isolated
SOFTWARE=1 node scripts/plan-history7.mjs out/plan-history
SOFTWARE=1 node scripts/plan-conflict7.mjs out/plan-conflict
SOFTWARE=1 node scripts/late-stock7.mjs out/late-stock
```

`verify_manufacture.py` needs OCP 8. It measures the two Ø4 mm bores,
checks the STEP volume and compares the build placements and meshes in
each downloaded 3MF. For isolated manufacturing checks, set `DIST` to a directory containing
only `cad/` and `customizer/`. Run `scripts/washers8.mjs` and
`scripts/plates8.mjs` with Node, each with a fresh output directory.
Use `scripts/verify_plates8.py` with the matching CLI in `CAD`, OCP and
lib3mf to replay the downloads and check geometry, placements and stale
source rejection.

## December 28 verification notes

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
