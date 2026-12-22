# M5 / M5.5 stabilization decision · 22 December 2026

**Accept private digital studies on the tested paths. Keep the distribution
and physical qualification holds.** Use the import estimate before
download and check the actual destination bed. A clean prediction cannot
guarantee placement, tool clearance or a successful print.

[Plan](plan.md) · [Five-minute replay](testing.md#five-minute-replay) ·
[Import results](compatibility.md) · [Packing](packing.md) ·
[Retention](soak.md) · [Timing](testing.md#prepare-timings) ·
[Upstream review](upstream/issues.md)

## What changed

* **Import risk:** Rust predicts a file-wide shift using manufacturing
  bounds. Dioxus previews it reversibly. Hazardous source-valid exports
  need explicit acceptance; invalid source geometry remains blocked.
  CLI: `prepare predict`, `prepare export --accept-recentering`.
  The original saved edited A1 moved −5.246 mm in Y in both desktop
  programs. On custom 150 mm profiles the two small files stayed centered.
  Their +53 mm shift on A1 shows why the profile matters.
* **Geometry exchange:** retain transformed, individually named Core
  objects. Both releases allowed independent single-object drags and
  uniform scale edits. The other world meshes survived. This does not
  qualify arbitrary editing tools or other importer versions.
* **Packing:** keep Edge as the first of eight bounded candidates. The
  centered PS1 witness fits, with the same five parts and 5 mm study gap.
  Missing and plate counts held across the comparison. More compact
  geometry can add import risk on a bed with exclusions (case 24).
  Repack only on request. The preserved examples and their checksums
  continue to represent the original arrangements.
* **Persistence:** keep the existing transaction bridge. Confirmed plan
  deletion restores v1 only when no plan remains, including in trash.
  Undo then Save restores the plan. Recovery can still retain a previous
  private body. Browser storage is not a permanent backup. Live allocation
  counts stayed stable within each startup path; JS heap and browser
  storage accounting require separate interpretation.
* **Responsiveness:** [serial rack tests](testing.md#quiet-rack-replay)
  showed no consistent current swap or coupon slowdown. The high swap
  tail recurred in one frozen M5 run, with an isolated 47.8 ms swap on
  current. Keep the cache. Prepare's selected export median increased
  from 244.45 to 259.40 ms in separate runs under different load.
* **Scope:** project and plan formats, PS1 dimensions, ordinary export
  paths, coupon and assembly restrictions, checked kernel builds,
  viewport crates and staged extraction remain in place. No production
  JavaScript or dependency addition. No new confirmed upstream issue.

## Local handoff

`Part-Studio-PS1.zip` is a private, ignored workspace file outside the
tracked source archive. The two independent generations matched byte for
byte (1,266,958 bytes). SHA-256:
`9e1735d13557b36975dc14c71d4b941fa41ea84c66a2647ef611bcdac8fa6637`.
Use `just follow-artifact` to check the local ZIP or `just follow-bundle`
to reproduce it in the pinned environment. [Member hashes](evidence/members.sha256)
· [README](handoff.md) · [Digital measurements](evidence/digital.json)
· [Blank comparison card](card.md).

The 22 payload files plus manifest contain only approved synthetic
geometry, separate sample projects, import reports, documentation and
comparison pieces. No vendor project, preset, session, user design or
toolpath. The one-cell plate is 42 × 42 × 6.25 mm. Both 3 U singles
are the same 41.5 × 41.5 × 24.8 mm geometry, one per file. Independent
STEP and mesh readings agree on size. Seated overlap was zero. Drawing
gauges and the 21 mm stack passed; deliberately shifted and oversized
controls interfered. See [PS1 sources and limitations](../m5/profile.md).
The shared kernel family and nominal dimensions leave physical fit open.

## Boundary

Keep the [distribution review](../m1/distribution.md) in force. No
printer access, slicing, G-code, print submission, upload, publication,
deployment, upstream modification or push. No new modeling editor or
M6 work. The smallest physical comparison remains conditional on separate
authorization. For further digital work, isolate the restored-project
UI overhead and measure the cost of preferring a risk-free layout over
the tightest packing on asymmetric beds.
