# Sharing an assembly with a STEP reference

**Treat editable designs, manifests and bundles as source files.** The
part's visibility, the reference flag and the geometry dropdown do not
redact them. In particular a manifest requested for a printable spacer
still describes the *whole* assembly. A STEP header may contain a name,
organisation, tool or path. The file body may itself be confidential.
Only open trusted inputs you may process. A SHA-256 match checks byte
consistency; it grants no licence and gives no assurance of fit.

| Action | Original STEP text and header | What to send |
|---|---|---|
| Save JSON / CLI `config.json` | Yes, in the reference component | Keep with the project |
| Download Manifest / `manifest.json` / `generate --json` output | Yes, under `configuration` | Keep private, including captured stdout |
| All files · ZIP / `bundle.zip` | Yes, in both JSON entries | Keep the entire archive private |
| Loose full or part STEP, GLB, STL or 3MF | No embedded source; printable geometry only | Share just the reviewed file if authorised |

For printing, choose **Full assembly** or a printable part, **3MF** or
**STL**, then **Download**. For a fitted world-space exchange choose
loose **STEP**. Review what the design and object names reveal. Never
send the entire CLI output directory. With a trusted local file:

```sh
dir=$(mktemp -d)
cad="${CARGO_TARGET_DIR:-target}/release/cad"
"$cad" generate design.json --format 3mf --out "$dir/job"
# Review and share only "$dir/job/assembly.3mf" if permitted.
```

Studio shows an adjacent status message linked with `aria-describedby`
on Save, ZIP and, for Manifest, Download. The messages appear when any
definition contains a STEP reference, even if it is hidden. There is no
extra confirmation click. Ordinary assemblies remain free of these
warnings. CLI file formats and compatibility are unchanged.

## What the regression exercises

* [Original wedge](../m3/references.md): use the manual slope frame there.
  At world `[12,24,15]` the washer normal is `(0,−1,4)/√17`. The native
  job should report contact, and its manufacturing STEP has one solid.
* [Generated bracket](../../scripts/fixture35.py): a 60 × 24 × 6 mm
  solid, two rows of seven through holes, one corner notch, fixed test
  metadata. The test inserts `M35_HEADER_9fa6bc` in `FILE_NAME`.
  [Browser replay](../../scripts/reference3.mjs) imports the bracket,
  applies world `[50,−10,8]` and 90° Z, then sets `manual` to `[4,3,6]`
  and 30° X. Attach `spacer-left.bottom_center` to that frame. The analytic
  measurement is zero. This is deliberately an **interfering** placement:
  the washer cuts into the bracket. A coincident anchor alone cannot
  certify a mechanical fit.
* [Audit](../../scripts/reference35.py) parses the JSON from Studio,
  CLI and both ZIPs. It checks byte-for-byte recovery and digest after
  decoding, tests every loose geometry download and every geometry member
  including decompressed 3MF entries for the sentinel, and excludes the
  reference IDs from part files. It checks OCCT solids against the three
  known printable poses, including the bore at `[47,−6,14]` pointing along
  `[0.5,0,√3/2]`. It reads the 3MF with lib3mf, matches build copies and
  STL triangles, and checks indexed GLB corners and normals against the
  transformed mesh. The inspected geometry does not establish that
  arbitrary user-provided metadata is safe to disclose.
* Interference controls: tilted washer on drilled solid → overlap
  (~65.15 mm³); wedge with a free washer above its low end, within the
  bounding box → **unknown**; move the washer to Z=25 → separation.
  `unknown` leaves the fit unresolved. The CLI includes reference
  instances even when they are excluded from manufacturing.
* The valid bracket is padded to 262143/262144/262145 bytes, or extended
  with unused point records to 4095/4096/4097 entities. Validate and
  generate through each inclusive limit; reject above it. Corrupted
  digest and malformed text must fail before recovery. The browser
  separately checks oversized, malformed and changed-digest inputs,
  history, replacement and reopening. It also reimports the three-solid
  manufacturing STEP, checks the worker failure, last accepted revision
  and disabled geometry downloads, undoes the failed import, rejects a
  4,097-record file and loads one at **both** inclusive limits.
  The [kernel test](../../crates/generators/src/assembly/reference.rs)
  exercises inches and a two-solid input that passes envelope validation
  and fails generation. See [all limits](../m3/references.md#limits-and-recovery)
  including 384 KiB per assembly, 256 faces and trusted-input restrictions.

No authorised real part was supplied or identified. No private file was
used for these results. For an authorised local check keep records outside
the repository: record coarse size, entity/face counts, load outcome,
known dimensions, anchor error and interference classification. Inspect
exports privately as above. Do not retain source, filenames, screenshots,
hashes, browser profiles, manifests, paths or model-specific logs in
shared evidence. The automatic audit is only for the public synthetic part.

## Release result

The [Chromium run](evidence/reference/results.json) passed all six
control/width checks with the part hidden. Pressing Enter on Save at
390 px produced the expected JSON. The observed page requests were
local GETs. Invalid digest left the design intact. Reimport of the
manufacturing STEP failed with `found 3` at revision 11, leaving revision
10 accepted. Undo, the exact-limit import and its undo reached revision
14. The [independent audit](evidence/audit.json) passed on the browser
and native files. Both recovered the expected bore centre and axis and
three print copies; overlap was 65.14928555 mm³. Neither geometry set
contained the header sentinel. Original source was recovered from every
expected JSON location. Test files and downloads stay outside the archive.
