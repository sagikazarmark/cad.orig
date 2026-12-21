# Packing decision before integration · 2026-12-22

Reviewed latest non-yanked sparse index records, static.crates.io
archives (Cargo.toml, docs, source, `.cargo_vcs_info.json`), and
GitHub issues including PRs (`issues?state=all&per_page=30`). Release
dates UTC. Links pin source. No MSRV declared except jagua. No maintenance
guarantee inferred from activity.

* [binpack2d 1.0.1](https://docs.rs/binpack2d/1.0.1/)
  [2023-02-05](https://github.com/InfinityTools/binpack2d/tree/5f037a9eb2fda00b97a659c9b5c053bc984b9a48)
  MIT, zero normal deps. `BinType` has MaxRects and Guillotine, no
  skyline. i32 with some i64 areas and i32 scores. Explicit isize IDs,
  padding per side, `Dimension::to_flipped` caller retry, insert Option,
  list rejects and pack_bins. No issues returned. Test MaxRects.
* [rectangle-pack 0.4.2](https://docs.rs/rectangle-pack/0.4.2/)
  [2021-05-03](https://github.com/chinedufn/rectangle-pack/tree/e541bbace6cce13cb5b82705c026f3d4c9582d88)
  MIT/Apache-2.0, zero. Generic group/item IDs, supplied bins sorted
  by size, u32 XYZ sections, insufficient-space error; rotation discussed
  as future work, zero-degree results. Group map ties need care.
  [Behavior discussion](https://github.com/chinedufn/rectangle-pack/issues/5).
* [crunch 0.5.3](https://docs.rs/crunch/0.5.3/)
  [2023-04-01](https://github.com/ChevyRay/crunch-rs/tree/f97be7f0793fa78e57fe8689676d38ce657904d6)
  MIT/Apache-2.0, zero. Generic data, single atlas, per-item None/Allowed
  quarter turn (infer by width), Err contains packed subset. Stable
  area + longest side sort, unchecked usize products (32 bits on web).
  [Benchmark PR](https://github.com/ChevyRay/crunch-rs/pull/5). Test.
* [guillotiere 0.7.0](https://docs.rs/guillotiere/0.7.0/)
  [2026-03-18](https://github.com/nical/guillotiere/tree/11f558ba8a2c80c23e6adb5934d73b352d81eee8)
  and [etagere 0.3.1](https://docs.rs/etagere/0.3.1/)
  [2026-11-30](https://github.com/nical/etagere/tree/e1e6a0b72d7e004e34698086e5e1882a6733bdad)
  MIT/Apache-2.0, euclid. Active atlas options (guillotine vs shelves);
  allocation handles, Option, i32 sizes, caller owns stable IDs, ties,
  rotation and multiple atlases. Respect internal limits including
  [handle capacity](https://github.com/nical/etagere/issues/42).
* [jagua-rs 2.0.0](https://docs.rs/jagua-rs/2.0.0/)
  [2026-11-07](https://github.com/JeroenGar/jagua-rs/tree/783a1f27171c3ee64c0ac7282d961ff210bb97ee)
  MPL-2.0, MSRV 1.90, 14 nonoptional normal dependencies including
  geo, rayon, slotmap. Active dependency updates. Irregular layout and
  collision engine; needs search policy, precision study, licensing
  and web review. Defer. Only finalists below built for wasm32.

No reviewed rectangle API supplies our complete fixed placements,
exclusions, margin/gap and bounded arithmetic policy. Explicit IDs and
stable sorting before calls, application-managed bins, inflate positive
sides once and extend bin equally, validate returned coordinates.

[Isolated bake-off](../../scripts/packing55/src/lib.rs) uses 0.01 mm
ticks, 50 release runs per case including independent checks, reversed
input control and exact equality on replay. [Results](evidence/packing.tsv)
include movable area and enclosing upper bounds from origin per plate;
pin/keepout use the same fixed rectangle (first/all plates respectively)
and explicit Edge fallback on obstructed plates, not native library wins.
No CAD time. Duplicate rejection precedes packing. Node 24 WASM replay
passed 68 method/case pairs including reversed controls. Stripped harness
raw / Node gzip(default) on `just m55-packing` replay: shelf + Edge
54,673 / 20,710 B; adding Max +22,986 / +7,411; crunch +13,637 /
+4,673; both 90,426 / 32,942 total.

Separate `trace` builds compare every emitted copy ID, plate and XYWH
in order for all four strategies. Native and WASM produced identical
900-line transcripts (68 case boundaries including rejection markers,
832 placements). SHA-256 for both:
`ad40c44d293daa6e78f62916a2385b9f9ef40b35e0eb607c399e252bd0ea9d3b`.
The TSV retains the original timing observations with `-` for absent
fields; the replay reproduced every non-timing column.

**Choose internal Edge.** It matches both finalists on plate counts here,
handles pins without a second solver and avoids atlas overflow and new
runtime dependencies. Shelf needed five plates for rails vs one. PS1
all fit and all occupy 20,959 mm² (34.6% of 246²); crunch encloses
214.5 × 130.5, Edge 219 × 130, shelf 214.5 × 172.5. The supplied
176.5 × 130.5 witness is tighter. Compactness is heuristic. No optimality
claim. Use finer integer units, bounded counts and stable identity ties
in production. See [architecture](architecture.md).
