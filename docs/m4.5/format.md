# Private exchange · project version 1

One UTF-8 `.cadproject.json` lets both clients check the entire input
before accepting any document. Inline source is repeated in copies. A ZIP
or external asset store would need extra path, decompression, consistency
and lifetime rules. A future project version could change asset ownership
or add other document types. No project paths, sidecars or network reads.

See the [synthetic example](../../examples/rack.cadproject.json).
`project_version` is independent of every design and assembly version.
`id` is opaque (32 lowercase hex digits), `name` permits duplicates
(1–128 UTF-8 bytes, nonblank, no control characters). `documents` is
ordered. `active` identifies one live entry. Each document has a
project-scoped `id`, `name`, positive `revision` counting committed
design versions, `trashed`, complete `design` and nullable `origin`.
An origin records `kind` (`variant` or `fork`), `source` ID and that
source's `revision` at creation. Links are historical. The revision is
not retained as a retrievable design. No propagation, replay or merge.
Restoring a trashed source makes its **current** state available.

The shared reader migrates assembly v1, checks the catalog including
[STEP envelope, digest and source budgets](../m3/references.md), and
rejects invalid IDs, links and versions even in inactive or trashed entries.
Generation separately checks actual solids. Up to eight designs including
trash, each within 1 MiB when pretty-printed as standalone JSON. The
9 MiB input budget leaves room for metadata; writers use compact JSON.
STEP remains 256 KiB/source and 384 KiB/assembly. Use trusted files.
Backups include trash, names, original STEP and headers. Browser import
creates a new project ID, preserves document IDs and history metadata,
and starts a new storage revision sequence. No recovery slot, editor
state, worker tickets, caches or geometry in the file.

Compare uses old → active parameter paths for the same model/version.
Objects use key order, arrays use index, rack bays use immutable IDs
with order shown separately. Numeric spellings compare by value. Missing
and null differ. Fit paths retain their wire names but show mm. Schema
units and XYZ mm/angles are shown where available. STEP is represented
by digest and decoded bytes. Equal inputs make no geometric claim.

```
cad=target/release/cad
run=$(mktemp -d)
"$cad" project pack examples/mount.json examples/subrack.json --out "$run/pair"
"$cad" project list "$run/pair/project.cadproject.json" --json
"$cad" project validate examples/rack.cadproject.json --json
"$cad" project extract examples/rack.cadproject.json 00000000000000000000000000000004 --out "$run/fork"
"$cad" generate "$run/fork/design.json" --out "$run/job"
"$cad" inspect "$run/job/assembly.step" --json
```

Pack accepts explicit standalone paths and optional `--name`. Output
filenames are fixed. Pack and extract use a new or empty directory and
reject symlink components, `..` and `fixtures`. Select a live document
by its full ID; restore a trashed entry in Studio before extraction.
List and pack identify documents without printing
labels or parameters. Use `--json` for stdout success (0), stderr
diagnostics (1); usage errors exit 2. Existing `generate --json`,
manifests and full bundles still disclose the active design.

The sample has a shifted **Editable assembly** active. Its ID ends in
`04`; the last command should report five solids. To reproduce the
coupon from your own backup, activate Nominal, choose Fit coupon, save
and download the updated project. Pass the Nominal ID from `project
list` to `project extract` and run the same `generate` command in a
fresh directory. `assembly.step` then contains four solids.
