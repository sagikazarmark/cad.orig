# Native CAD CLI

From the repository root in the development shell, build against the verified
OCCT archive. `cargo run -p cad-cli` still selects the original gauge CLI.
Use `--bin cad` for the shared model catalog:

```sh
scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
cad=target/release/cad
"$cad" list --json
"$cad" describe enclosure --json
mkdir -p out
"$cad" schema enclosure
"$cad" defaults enclosure >out/enclosure.json
"$cad" validate out/enclosure.json --json
"$cad" generate out/enclosure.json --out out/enclosure
"$cad" inspect out/enclosure/assembly.step --json
```

`list` shows model IDs, versions, names and descriptions. `schema MODEL`
prints the schema for the `parameters` object. `defaults MODEL` prints a
complete, versioned design suitable for editing and reloading. Use
`presets MODEL` and `defaults MODEL --preset NAME` for named configurations.
`validate` checks that document using the catalog's validator without building
geometry. `generate --model MODEL` uses the model's defaults directly.

## Output contract

Choose a new or empty directory with `--out`. Use a separate directory for
each run. Output paths containing `..`, symlinks or `fixtures` are refused.
Files are opened with exclusive creation. Use a trusted parent directory;
concurrent changes to its directory tree are outside these safeguards.
On an interrupted or failed write there may be partial files. Discard that
run. Keep sensitive designs, configurations and derivatives private.

`--format step,stl,glb,3mf,zip` is the default. Select a subset with e.g.
`--format step,stl`. Each successful generation writes:

* `config.json` (reloadable design) and `manifest.json` (job metadata);
* `assembly.<ext>` for each requested geometry format and
  `parts/<id>.<ext>` once per non-reference part definition, including
  designs with a single part;
* `bundle.zip` when ZIP is selected, using the job's bundle exporter.

STEP (mm) and GLB (metres, Y up) use assembly placements. Import STL as
mm. STL and 3MF arrange printable copies using the job's print poses.
`manifest.json` includes the transforms under `export.build`. Verify that
the layout fits your build plate. `--format` controls files outside the ZIP;
the bundle always uses its own full set of formats.

`inspect` reads STEP in millimetres. `--json` includes the solid count,
aggregate bounds, dimensions, face count and summed volume in mm³, plus
per-solid measurements. Overlaps count once per solid in the sum.

## Automation

`--json` writes successful results to stdout. For `validate` this is
`{"valid":true,"diagnostics":[...]}`; for `generate` it is the exported
manifest. Check the exit code first. Runtime failures exit 1 and with
`--json` write `{"valid":false,"diagnostics":[...]}` to stderr, including
read failures and malformed JSON. Diagnostics have `path`, `code`, `message`
and `warning`. Parameter paths are JSON pointers within `parameters`;
an empty path denotes a document-level error. Warnings allow generation.
CLI usage errors exit 2 with Clap's help on stderr.

Run `scripts/cli1.sh` from the repository root with Python 3 available.
It builds the release binaries with the verified wrapper and leaves fresh
outputs under `out/cli1-*/<model>/` for independent inspection.
