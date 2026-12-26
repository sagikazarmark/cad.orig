# Local template workflow (M4)

The [version 1 contract](model-forms-m3.md) now has local writers and
readers in CAD Studio, Customizer and `cad`. This is a private prototype.
Publishing downloads a file. It does not upload the design, register a
generator, save a project or convert a compiled generator into a solid.
Exact base snapshots remain on hold.

## Try the mounting plate

Run `ENGINE=podman just model-forms-m4` with the [M2 prerequisites](model-forms-m2.md).
Serve `dist` with `python3 -m http.server 8080 --bind 127.0.0.1 --directory dist`.

1. In [CAD Studio with part editing](http://127.0.0.1:8080/cad-studio/?parts),
   use **Open JSON** to open [mount.json](../examples/sketch/mount.json).
   In **Export**, choose **Publish template**. Only supported, accepted
   solids with eligible dimensions offer this action.
2. Set the name, namespace, ID, revision, description and rights notice.
   Change the revision when changing the definition. Select `width`, rename
   the label to **Rail length**, set the range to 10–200 mm and step to 1.
   Select `height` and move it above `width`. The applied values are defaults.
   Studio uses the native IDs as public keys. Renaming or reordering fields
   leaves the bindings intact.
3. **Preview form** checks the proposed inputs in a separate worker. Set
   Rail length to 100. Wait for **Geometry checked**, name the preset
   **Wide** and choose **Add preset**. Only named presets are included;
   preview edits never overwrite the applied part. Review the notice, confirm
   rights and **Download template**. The file includes the entire construction,
   including unselected parameters. Share only material you can disclose.
4. Open a [standalone Customizer tab](http://127.0.0.1:8080/customizer/?model=washer).
   Use **Open JSON** with the downloaded `part.cad-template.json`. Choose
   **Wide**. The plate grows from 80 to 100 mm and the bore center moves
   from 68 to 88 mm. The formula remains read-only. **Download variant**
   saves the definition and nondefault values. Reopen it with **Open JSON**.
   **Reset** returns to the source literals.
5. **Prepare** uses the accepted geometry. Arrange and download the plate
   before returning to Design. Layouts are temporary. **Back to design**
   restores the previous standalone design. Download changes before leaving.

### CLI

Run these commands from the repository root with the Studio download in
the current directory. Use a fresh output directory for each build.

```sh
target/release/cad template describe part.cad-template.json
target/release/cad template validate part.cad-template.json
printf '{"width":95}\n' > out/width.json
target/release/cad template generate part.cad-template.json --preset Wide \
  --overrides out/width.json --format step,stl --out out/plate-95
target/release/cad inspect out/plate-95/assembly.step
```

`describe` returns the public descriptor, opening values and notice.
`validate` builds defaults, presets and opening values with OCCT. `generate`
starts from the opening values or the named preset, then applies the public
overrides and builds at manufacturing quality. The hand-authored
[M3 fixture](../examples/templates/mount.json) uses `span` for `width`.
Always check public keys with `describe`.

Keep `variant.cad-template.json` to reopen the form. Open `config.json` in
Studio to edit a separate native copy with the chosen dimensions applied.
That copy contains the solid history alone. Keep the original template
and its notice when revising the public interface.

## Boundaries and verification

- Version 1 accepts only unsuppressed sketches, extrusions and pockets.
  Selection is limited to positive literal millimetre dimensions used by
  the output. The writer goes through the same bounded reader as imports.
- Customizer checks each distinct default, preset and opening configuration
  in an isolated worker before replacing the current design. A newer edit,
  file selection or Prepare invalidates the opening. The retained worker
  rebuilds the accepted selection for preview, export and Prepare. Arbitrary
  later edits still need a successful build.
- Load the apps and complete the first template opening with the local
  runtime available. During that template session the validation worker
  stays available for offline replacements. A reload or worker restart may
  need the runtime files again.
- Templates use a standalone session. A project stores native designs and
  cannot preserve this interface. Open a separate standalone tab while a
  project is active. No template or temporary print plan is autosaved.
- `scripts/model-forms-m4.mjs` transfers a Studio download into a fresh
  Chromium profile. It measures bore positions in exported STL meshes,
  checks CLI regeneration and STEP volume, downloads a 3MF plate, exercises
  failed and delayed replacements and reopens a variant after changing the
  construction under the same identity. See `runtime/summary.json` in the
  fresh `out/model-forms-m4.*` directory for measurements and artifacts.
