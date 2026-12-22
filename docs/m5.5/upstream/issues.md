# Upstream review · 2026-12-22

**No new confirmed public upstream defect. No issue, comment, PR or
upstream edit.** Reviewed the [M5 ledger](../../m5/upstream/issues.md)
and [M4.5 storage findings](../../m4.5/upstream/issues.md). The existing
transaction bridge remains in use. No new storage binding, renderer or
kernel workaround was required.

|Observation|Contract / release / duplicate review|Disposition|
|---|---|---|
|Generic geometry recenters on GUI import|[Desktop tests](../3mf-compatibility.md#desktop-results), Bambu Studio v02.09.02.65 and OrcaSlicer v2.5.4. Core allows rearrangement. Relative placement and independent position editing passed.|Recheck bed exclusions after import. No report.|
|Third name missing from Orca's shared control metadata|The third build item references the second mesh. The source supplies only two resource names; the vendor project writer splits these into three top-level objects. No guarantee of synthesized names. All distinct PS1 names survived.|Retain distinct resources. No demonstrated contract breach.|
|Three control encodings, native and worker output|Strict lib3mf 2.5.0 and direct OPC/XML agreed on resource counts and world transforms. PrusaSlicer 2.9.7 `--info` reports object-local bounds.|No unsupported world-position inference from that command. No reader defect.|
|Library rotation, fixed obstacles, atlas arithmetic and packing quality|[Package source, licenses, release tags, issue/PR review and measurements](../packing-research.md). Rotation and placement policies differ by API. Checked outputs fit the tested numeric range.|Application requirements and heuristic tradeoffs. No demonstrated breach.|
|Narrow Design bar overflow, native test match missing new formats|Reproduced after adding controls and variants here.|Local integration fixes `ad55ba4`, `02ee419`.|
|A missing doctest rlib during overlapping archive builds|The compiler output directory was shared across source roots. The [previous ledger](../../m5/upstream/issues.md) records related local build interference.|Serialize archive builds. No standalone upstream reproducer.|

Read-only GitHub issue/PR searches included both states. For each of
`bambulab/BambuStudio`, `OrcaSlicer/OrcaSlicer` and
`3MFConsortium/lib3mf`, used:

```sh
gh api -X GET search/issues -f "q=repo:$repo 3mf instances import" -F per_page=3
gh api -X GET search/issues -f "q=repo:$repo 3mf recenter" -F per_page=3
```

Returned 12/0, 21/1 and 1/0 results respectively. This was triage, not
an exhaustive duplicate search for any specific bug. If the GUI card
demonstrates a defect, first isolate the minimal synthetic key, compare
the current stable release and upstream source with the documented
contract, check the owning repository, existing reports, PRs and issue
template again. Keep private geometry, machine paths, browser profiles
and project data out of public reports.
