# Five minutes with `cad solid`

In the repository's `devenv shell`, use a **new output directory**. These
are synthetic parts for private digital studies. STEP is part-local,
STL and Core 3MF use print placement. All sizes below are millimetres.

```sh
just m5-cli
cad=target/release/cad
s=examples/solid
mkdir -p out
work=$(mktemp -d "$PWD/out/solid-tour.XXXXXXXX")
"$cad" describe solid-part --json
"$cad" defaults solid-part
for part in plate case bracket common key ring; do
  "$cad" solid replay "$s/$part.replay.json" --evaluate --out "$work/$part"
  "$cad" validate "$work/$part/design.json" --json
done
```

Every transcript starts with the same cube. Its one atomic batch removes
the default IDs, adds dimensions and linked operations, and selects a
solid. In `ring.replay.json` look for `outer/2`: changing the outside
diameter also changes the bore. Try `case.edits.json` or `bracket.edits.json`
with the corresponding source.

```sh
"$cad" solid replay "$s/ring.edits.json" --source "$work/ring/design.json" --evaluate --out "$work/bigger"
"$cad" solid expression "$work/bigger/design.json" 'inner'
"$cad" generate "$work/bigger/design.json" --format step,stl,3mf --out "$work/ring-parts"
```

Changing only `outer` to 24 gives a Ø12 bore. The height stays 6.
The predicted volume is `π × (12² − 6²) × 6 = 648π` mm³.

```sh
plate=$work/plate/design.json
"$cad" solid expression "$plate" 'width / 2 - inset'
"$cad" solid explain "$plate"
"$cad" solid apply "$plate" "$s/width.apply.json" --out "$work/wide"
"$cad" solid expression "$work/wide/design.json" 'width / 2 - inset'
"$cad" solid replay "$s/plate.edits.json" --source "$plate" --evaluate --out "$work/final"
"$cad" generate "$work/final/design.json" --out "$work/exports"
"$cad" inspect "$work/exports/parts/root.step" --json
```

Expect 42 then 52 for the X offset. The full edit transcript also changes
Ø4.5 to Ø6, suppresses/restores the cut, moves the tool row and renames a
dimension. Undo and redo affect the label. The final printed inventory has
one `root`, 120 × 60 × 5, volume about 35365.841 mm³. For a 1-row pattern
apply `row.apply.json` to the original plate, then `nested.apply.json` to
that result to rebuild four holes. Open any complete `design.json` with
Studio **Open JSON** for a read-only preview.

```sh
"$cad" solid apply "$work/common/design.json" "$s/disjoint.apply.json" --out "$work/bad"
if "$cad" generate "$work/bad/design.json" --out "$work/empty" --json; then exit 1; fi
"$cad" solid apply "$work/bad/design.json" "$s/repair.apply.json" --out "$work/fixed"
"$cad" generate "$work/fixed/design.json" --out "$work/overlap"
"$cad" prepare arrange "$plate" --out "$work/plan"
"$cad" prepare export "$work/plan/project.cadproject.json" --plate 1 --out "$work/print"
```

The intentional `build.empty` is a real disjoint intersection. The
repair restores a 500 mm³ overlap. `prepare arrange` explicitly requests
placement. Review the project before use and keep private backups; no
printing or physical qualification is part of this tour.
