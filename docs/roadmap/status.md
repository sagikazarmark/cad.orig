# Implementation ledger

[Plan](README.md) · [Decisions](decisions.md) · [Runbook](execution.md)

**M7, M8.0–M8.3 and M9 passed for private engineering.** The owner deferred
[M8.4 and M8.5](receipts/M8.4.md) until a real component is selected.
M10 requires M8.5. The installed [M9.8](receipts/M9.8.md#final-verification)
set is `out/m98/evidence/W.y6l0SS3B/matched`. The M9.7 rollback set is
`out/m97/evidence/W.tdADCK6t/matched`. M9.6 and M9.5 are in
`out/retry96/evidence/{final,prior}/matched`.
Earlier runs used
`out/m7-b6m2c38k` for the accepted split build, `out/m7-_gidlil1` for
the tested rollback, `out/m7-mkvzdevw` for the last combined application
and `out/m7-o_dd5f8r` for M7.0.
See the [handoff](handoff.md) and receipt below.

**Owner amendment during M7.2:** [current applications and formats](decisions.md#2026-12-24--scope-amendment-current-applications-and-formats)
supersedes compatibility-only requirements across the remaining batches.

Use `pending`, `in progress`, `blocked`, `deferred` or `passed`. Link the receipt in
the final column. A parent batch passes only after its substeps and checks
pass. No required check can be waived by the implementing agent.

| Batch | Deliverable | Prerequisite | State | Receipt |
|---|---|---|---|---|
| [M7.0](m7.md) | Baseline and characterization | Accepted direction | passed | [M7.0](receipts/M7.0.md) |
| M7.1 | Input contracts and manufacturing | M7.0 | passed | [M7.1](receipts/M7.1.md) |
| M7.2 | Project persistence | M7.1 | passed | [M7.2](receipts/M7.2.md) |
| M7.3 | Solid modeling | M7.2 | passed | [M7.3](receipts/M7.3.md) |
| M7.4 | Assembly resolution | M7.3 | passed | [M7.4](receipts/M7.4.md) |
| M7.5 | Headless composition and clients | M7.4 | passed | [M7.5](receipts/M7.5.md) |
| M7.6 | Independent Prepare | M7.5 | passed | [M7.6](receipts/M7.6.md) |
| M7.7 | Shell and workspace ownership | M7.6 | passed | [M7.7](receipts/M7.7.md) |
| M7.8 | Independent builds and current routes | M7.7 | passed | [M7.8](receipts/M7.8.md) |
| M7.9 | Separation gate | M7.8 | passed | [M7.9](receipts/M7.9.md) |
| [M8.0](m8.md) | Component requirements and tasks | M7.9 | passed | [M8.0](receipts/M8.0.md) |
| M8.1 | Library and configuration | M8.0 | passed | [M8.1](receipts/M8.1.md) |
| M8.2 | Variants and comparison | M8.1 | passed | [M8.2](receipts/M8.2.md) |
| M8.3 | Inspection and print workflow | M8.2 | passed | [M8.3](receipts/M8.3.md) |
| M8.4 | Personal component | M8.3 + owner brief | deferred | [M8.4](receipts/M8.4.md) |
| M8.5 | Customizer acceptance | M8.4 | deferred | [Deferral](receipts/M8.4.md) |
| [M9.0](m9.md) | Solver, kernel and reference studies | M7.9 | passed | [M9.0](receipts/M9.0.md) |
| M9.1 | Sketch document and commands | M9.0 + decisions | passed | [M9.1](receipts/M9.1.md) |
| M9.2 | Planar sketch interaction | M9.1 | passed | [M9.2](receipts/M9.2.md) |
| M9.3 | Constraints and dimensions | M9.2 | passed | [M9.3](receipts/M9.3.md) |
| M9.4 | Extrude and pocket | M9.3 | passed | [M9.4](receipts/M9.4.md) |
| M9.5 | Revolve | M9.4 | passed | [M9.5](receipts/M9.5.md) |
| M9.6 | Selection and repair | M9.4 | passed | [M9.6](receipts/M9.6.md#final-verification) |
| M9.7 | Fillet and chamfer | M9.6 | passed | [M9.7](receipts/M9.7.md#final-verification) |
| M9.8 | Authoring acceptance | M9.5 + M9.7 | passed | [M9.8](receipts/M9.8.md#final-verification) |
| [M10.0](m10.md) | Exchange feasibility | M8.5 + M9.8 | pending | — |
| M10.1 | Exact snapshot | M10.0 + snapshot approval | pending | — |
| M10.2 | Open in CAD Studio | M10.1 | pending | — |
| M10.3 | Template contract | M10.0 + template approval | pending | — |
| M10.4 | Author, consume and regenerate | M10.3 + schema review | pending | — |
| M10.5 | Evidence and adoption decisions | Both track outcomes | pending | — |
