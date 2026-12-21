# Decision before implementation · compiled adapters

`rg 'modular-subrack|subrack::|prototype_parts|bom_text|\\.model' crates`
found product coupling in catalog generation, assembly reference validation,
project parse/derive, CLI materialize and BOM export, cad-kit ZIP and Studio
main, projects, assembly, views and the rack editor. Keep the existing
`Parameters → Spec → Design` boundary and extend Entry. A hierarchy of
generator, reporter, materializer, exporter and UI traits would duplicate
the feature-gated Build/Anchored registration and complicate simple solids.
Choose optional function pointers and fixed names instead.

* Headless family metadata and optional layout callback live with each
  compiled entry. Presence answers historical fork eligibility; only invoking
  the callback on a validated design establishes current availability.
  Return an ordinary v2 document and report/text. Adapter owns historical
  manifest key and optional coupon declaration. Never read operations from
  project data. Preserve assembly v1 lookup, gauge benchmark fields and
  the explicit four-ID prototype guard. Use fixed `bom.json`, `bom.txt`.
* Studio chooses a Rust editor by registration, falling back to Schemaform.
  Keep assembly/STEP interaction and rack selection/isolation local. A move
  previews locally, then uses existing history and engine tickets. Only active
  Design crosses cad-runtime to cad-worker → generators → cad-kit. CLI
  calls the same registry. No geometry dependency in layout or project.
* Example: layout snapshots `[plate 3×2, a:2×1, b:1×2, c:d:1×1]`
  → plate root and four children at centres (42,21), (105,42), (21,63),
  (63,63) z=2. Group equal component designs, excluding occurrence ID,
  position and rotation from geometry. A fork embeds all recipes. Project
  v1 keeps the historical source ID/revision; edited or trashed sources
  remain valid ancestors. No live references.
* Third family budget: one generator module and registration in generators
  lib.rs, optional new component registration in assembly.rs if new local
  shapes are required, optional Studio editor. Zero persistence, worker,
  CLI logic or generic export edits. Exercise an assembly family reusing
  existing components and the default editor. Rebuild all clients together.
