# M5.5 decision · 22 December 2026

**Accept Prepare for private layout studies and geometry exchange on the
tested paths. Hold vendor GUI compatibility, physical qualification and
distribution.** A successful export means the requested plate passed
the documented geometry checks. Keep the editable project separately.

[Hands-on demo and files](demo.md) · [Plan](plan.md) · [Architecture](architecture.md)
· [Packing](packing-research.md) · [3MF review](3mf-compatibility.md)
· [Testing](testing.md) · [Measurements](measurements.md)
· [Upstream review](upstream/issues.md)

|Area|Decision and evidence|
|---|---|
|Studio|Accept the tested Chromium path. Five independent PS1 copies on one nominal A1; collision prevents download, Undo restores the layout, bins `c` and `d` move independently and `a` turns. Save, browser restart, CLI replay, profile changes, source review and two-plate navigation passed. [Screenshots](evidence/browser/). No cross-browser, accessibility or touch qualification for the new workspace.|
|Placement|Use the internal integer edge heuristic. All 68 native/WASM comparisons agreed, including reversed inputs. The default 219 × 130 mm group is centered at (128,128). A tighter witness exists. No optimality claim. The 150 mm test bed requires at least two plates by area and fits in two (3 + 2). The 420 mm restricted rail remains unplaced. Never scale, split or silently omit a request.|
|Validity|Require current source, exact root inventory, allowed rigid poses, seated production geometry, usable bed, height, exclusions and pair separation. Preserve invalid working positions for correction. Block incomplete all-plate export. Allow deliberate partial export of an independently valid nonempty plate. Preserve the four-specimen coupon restriction. No process or tool-motion guarantee.|
|Persistence|Keep the existing transaction bridge. A plan commit upgrades the private file to v2 without advancing the design revision. V1 remains the output without plans. The frozen M5 CLI refused v2 and the old browser left the stored row unchanged. A source change requires review even after reverting the design. Keep a v1 backup for old readers.|
|Core files|Accept separate named mesh resources and transformed build items. Strict lib3mf 2.5.0, direct XML/topology, legacy vertex comparisons and PrusaSlicer 2.9.7 information checks passed on PS1. One portable Core file per plate. Browser and native packages agree geometrically; byte hashes differ across targets. [World checks](evidence/geometry.json) · [Handoff hashes](evidence/SHA256SUMS).|
|Bambu Studio|**Unverified.** Inspected v02.09.02.65 source. No installed GUI found. Generic imports can recenter. No observed prompt, absolute-placement or independent-edit claim.|
|OrcaSlicer|**Unverified.** Inspected v2.5.4 source. No installed GUI found. Grouping and placement depend on import route. No observed result for editing just one identical object.|
|Performance|Accept local editing at this scale. Both 20-run campaigns had sub-2-ms p95 for the measured bed edits. Exports took hundreds of ms. The two 1,000-interaction runs held live allocation counts and GPU uploads steady; JS and browser-reported disk usage increased. Investigate longer storage runs before claiming a plateau.|
|Compatibility|Ordinary native row and single-object geometry are unchanged against frozen M5. Keep the existing assembly, loose file, manifest, bundle and prototype paths. No change to `projects/dioxus-viewport`, the IDB schema or the production dependency set.|
|Privacy and distribution|Continue the [M1 hold](../m1/distribution.md). The geometry files omit project metadata and references; shape alone may disclose a design. The private project can retain STEP text, paths, names and trash. Synthetic examples and reproducible recipes are tracked locally. No upload, upstream filing, publication or deployment.|
|Physical|Hold. Nominal A1 dimensions and 5 mm study spacing do not qualify material, support, brim, purge, clip, tool or sequential clearance. [PS1 limitations](../m5/decision.md) still apply. No toolpath generation, printer access or print test.|

## Evidence boundary

Baseline `17e7bd66f55105991e8f1e7f56cce6f70081dee4`. Research and
pre-integration controls `b697843`, `f9cc5bc`, `fe4e97b`; core and
CLI `e49f514`, `64a7d54`; worker and Studio `5378296`, `62aa65e`,
`ad55ba4`; threaded coverage `02ee419`. Last production changes
`4b6ce5d` and `c59290c`. Checker `77365d2`, recorded measurements
`b0ebe77` and `86f028c`, cross-target trace `53a363a`, selected and
private-input browser controls `a596106` and `a58e600`. These are
local commits. No remote CI run is claimed.

The local `out/m55/private/` set was reproduced separately under
`out/m55/complete/private/`; all eleven checksums matched. The
`out/m55/complete/browser/` downloads matched the four
[browser checksums](evidence/browser/SHA256SUMS). The full checker and
the individual `just` gates are described in [testing](testing.md).
The old compiler-output collision and the narrow-header regression
were local issues. The workflow lint passed with actionlint 1.7.12.

The local project, M5 and M5.5 native tests, Studio and worker lint,
M5 and project smoke tours and all four offline summaries passed.
This included 34 headless generator tests and 51 with the kernel.
`just legacy-release` passed in the separate tracked archive at
`02ee419` using the local compiler caches. It preceded the last recovery
and constraint edits. It exercised seven native/worker cases, M3
assembly and reference readers, and historical Firefox and WebKit
controls with information-only slicer checks. The final Studio build
was used for the Prepare, M5 and project smoke tours. `just configurator`
passed including the rack and M3.5 exercises; its auxiliary allocator
distribution was built before the final draft changes. The two Prepare
soaks used the updated allocator distribution. The last browser replay
(`out/m55/privacytour/`) also checked the selected second plate,
four-specimen coupon and an assembly with a hidden printable spacer,
a STEP reference and a private inactive document.

## Smallest next experiment

On an offline machine with each stable GUI, run the [manual card](3mf-compatibility.md#manual-card--both-guis-unverified)
on `distinct.3mf` then the edited A1 file. Compare Open with geometry
import. Measure the asymmetric landmark and relative vectors, change
only one repeated object, and capture the object tree before and after.
If the edit is linked or the geometry moves, compare the shared and
baked controls before considering another encoding. Keep any physical
study, face-down picking, nesting, vendor project work and M6 separate.
