# Five-minute private demo

Follow the [README local quickstart](../../README.md#local-quickstart)
to build the matching Studio and CAD worker. From the project shell:

```sh
scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
python3 -m http.server 8785 --bind 127.0.0.1 --directory dist
```

1. **0–1 min.** Open [Modular subrack](http://127.0.0.1:8785/studio/?model=modular-subrack&debug).
   Inspect the 3U field and the 73 remaining positions. A is 0–25, B is
   25–55. Select B. Press **+5 mm**: X changes from 32.5 to 37.5.
   **Undo**, then **Swap with next + repack**. B starts at 0 and A at 30.
   Teal follows B. **Isolate bays** hides the bands and rail. Orbit and
   zoom, then **Show all parts**.
2. **1–2 min.** Try `5.` in Start slot. The prior scene remains, downloads
   are disabled. Escape cancels. Set Printed 4U, channel 2.9, nut 6.1,
   bore 3.8, **Apply** once. Check 177 overall, opening 120. **Save JSON**
   to `out/study.json`, then **Open JSON** on that file. Editable designs,
   manifests, BOMs and All files ZIPs are private. The field is oversize.
3. **2–3 min.** **Fit coupon** retains the fit and field settings. Download
   **All files · ZIP** for private `bom.txt`, `bom.json`, STEP and print
   files. **Coupon ZIP** contains just `plate.3mf` and four local STLs.
   Or select the slide and 3MF for one copy. Check
   [nominal orientation](test-card.md). Return via **Field study**.
4. **3–4 min.** In another shell run the following. Substitute the saved
   design for `$src` to reproduce your edits. Always use new destinations.

   ```sh
   mkdir -p out
   run=$(mktemp -d "$PWD/out/subrack.XXXXXXXX")
   cad=target/release/cad
   src=examples/subrack.json
   "$cad" validate "$src"
   "$cad" materialize "$src" >"$run/fork.json"
   "$cad" generate "$src" --out "$run/field"
   "$cad" interference "$run/fork.json"
   "$cad" generate examples/subrack-coupon.json --out "$run/bench"
   "$cad" inspect "$run/bench/assembly.step" --json
   ```

   The CLI writes `prototype.zip` only for coupon jobs with ZIP selected.
   `assembly.step` is seated world geometry. `assembly.3mf` uses independent
   print poses. The default coupon has four bodies, 125 × 60 mm footprint.
5. **4–5 min.** Choose **Open as editable assembly**. Select the second
   guide, increase its X offset by 5, apply, undo, redo, save the fork
   separately and reopen it. The deck and device follow. **Download source
   JSON** in the originating tab recovers the unchanged compact design.
   Returning discards unsaved fork edits. A reopened fork in a new tab has
   no source link. Use `cad generate` on either saved file.

Also available: [swapped 4U](../../examples/subrack-swapped.json),
[default editable fork](../../examples/subrack-fork.json) and
[scope and limits](mechanics.md). No physical work was performed.
