# M5 · private decision

**Use the six-cell workflow locally for design studies. Hold printing
approval and distribution.** A complete public or physical product would
need separate evidence. [Demo](demo.md) · [Plan](plan.md) ·
[Measurements](measurements.md) · [Replay](testing.md) ·
[Upstream ledger](upstream/issues.md)

|Area|Decision and boundary|
|---|---|
|Compiled platform|Accept privately. One catalog serves discovery, schema, validation, compilation, CLI reports and historical fork eligibility. Rack and PS1 expand to ordinary assemblies. A disposable third entry used the default editor and CLI without a project, worker or exporter change. New local solids still require component registration. [Authoring](architecture.md).|
|Digital fit|Pass on the tested PS1 cases. The native and worker assemblies contain five valid solids. Four contacts at the plate, no bin overlaps. Both paths passed independent STEP, GLB, mesh and slicer information checks. Section and intersection controls detected intentional faults. [Dimensions](profile.md).|
|Cross-implementation|Limited pass against independent sections reconstructed from Stu142 drawings in both directions and stacked. The drawing gauge and generator share a kernel family. No direct comparison with an original Autodesk file, printed part or arbitrary community implementation. [Sources and differences](gridfinity-research.md).|
|Physical|Hold. Nominal clearances have no process allowance, and the 0.4 mm plate edge and 0.6 mm lip rim warrant testing. No material, retention, strength, warping or physical fit data. No printer actions or toolpaths.|
|Usability|Accept the tested private Chromium path. Drag, independent click and keyboard controls, one-step undo, single/shared changes, copies, restart, comparison and fork were exercised. Firefox and WebKit checks cover grid edits and storage. No human study, screen reader qualification, mobile touch-drag validation or display latency claim.|
|Storage|Keep v1 and the small JS transaction layer. The tested higher-level adapter persisted an aborted write. The lower-level alternative lacked the strict option. Existing projects transferred both ways. M4.5 refused an inactive new model without changing either stored body or its revision. [Storage](storage.md).|
|Distribution|Hold. Preserve private source, projects and CAD outputs, including full ZIPs. No license grant inferred from community measurements. Existing [OCCT and source review](../m1/distribution.md) remains in force. No distribution or deployment change.|

## What remains

* In the [serial repeat](measurements.md#serial-repeat), a local grid
  preview took 9.70 ms median, committing the move 55.15 ms and opening
  the layout 1.04 s. Repeated placement reused geometry. Height and divider
  edits took about a quarter second each. The rack's steady memory use
  increased and several p95 times were higher, especially swap and coupon.
  Keep both runs for comparison. No general speed guarantee.
* The sample plate and four bins occupy a 354 mm row in the combined
  print mesh. Choose individual part exports and use the quantity list.
  The assembly pose is for review. There is no automatic packing.
* PS1 intentionally stops the socket short of a knife edge and trims the
  lip. The profile does not include magnet or screw features. The stock
  plate floor cannot contain the nominal recess, and a through-floor
  failure is possible with the minimum bin floor. Leave those options
  and accessory geometry for a separate material budget and section test.
* Keep private backups and wait for **Saved locally**. A confirmed editor
  input may later fail in the kernel. Browser storage can still be lost.
  Opening with `?model=` explicitly starts a loose design.
* The smallest useful physical experiment, **only after separate
  authorization**, is a one-cell plate and two identical 3 U singles on
  one controlled process. Measure edge and rim continuity, actual taper
  and seating at the floor, lateral clearance, rocking and removal, then
  stack at 21 mm and check again against a known independent part. Record
  discrepancies before extending the interface. Do not silently change PS1.
  No next milestone is authorized by this decision.
