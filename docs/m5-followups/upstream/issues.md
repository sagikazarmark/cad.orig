# Upstream review · 22 December 2026

**No newly confirmed upstream defect.** No new issue, PR, comment or
upstream edit. Review included the [M5.5 ledger](../../m5.5/upstream/issues.md),
[M5 storage reproducer](../../m5/upstream/issues.md) and
[M4.5 bindings review](../../m4.5/upstream/issues.md).

|Observation|Contract, release and investigation|Disposition|
|---|---|---|
|GUI group moves on import|[Core §4 and release source paths](../../m5.5/3mf-compatibility.md) permit rearrangement. Bambu Studio v02.09.02.65 and OrcaSlicer v2.5.4 center the group in the tested UI paths. Matching 150 mm profiles preserve centered files.|Model and warn locally. No absolute-placement contract.|
|Shared control has a blank third name in Orca|Two named resources serve three items. [Saved-file comparisons](../compatibility.md) found three independently scalable objects. Every distinct PS1 name survived.|No guaranteed third resource name. Keep distinct resources.|
|No change after a Scale attempt|Detected by the mesh checker in automated GUI calibration. Explicit field focus, uniform input and commit succeeded in fresh sessions.|Driver timing/selection. No reproducible linked edit.|
|Different native and WASM triangle connectivity|Both passed strict lib3mf v2.5.0, oriented manifold and vertex checks. The release API does not promise identical tessellations across targets.|Use world geometry and volume across targets; require oriented face preservation through GUI saves.|
|Preview transform survived return to original|Reproduced in local Dioxus styles. Explicit `transform:none` and a measured round trip fixed it (`5d4c18a`).|No stand-alone library contract violation established.|
|Storage rollback, disk growth, browser diagnostics|[dioxus-storage #26](https://github.com/eftech93/dioxus-storage/issues/26) still OPEN on lookup. The existing bridge passed 15 strict transactions including interrupted writes. Isolated repeated writes showed reclamation. Firefox logged a browser-internal URL classifier diagnostic; the serial restart and download passed.|Retain bridge. No duplicate or independent new reproducer.|

Read-only GitHub checks used `gh api repos/OWNER/REPO/releases/latest`
and `gh api -X GET search/issues -f "q=repo:OWNER/REPO 3mf scale instances" -F per_page=4`
(both states, issues and PRs). Bambu: 3 hits, #13568, #496, #10289.
Orca: 20 hits; first four #18031, #17800, #11991, #13548.
3MFConsortium/lib3mf: zero. `repo:eftech93/dioxus-storage transaction abort`
returned only #26, also checked with `gh issue view`. This was a targeted
screen. A new report would require an isolated public reproducer,
verification against the owning release and documented contract, and
specific searches across existing open and closed issues and PRs. Keep
private geometry, profiles and security concerns out of public reports.
