# M6.45 · private evidence receipt

[Part-Studio-M6.45.zip](../../Part-Studio-M6.45.zip) · 29,805,987 bytes ·
1,954 files · 75,131,245 bytes extracted. SHA-256:

```
ead815dfd71fc00bd4e0865a68328234a7198080c093ef71d8406554b0c0dd41
```

`SOURCE.txt` identifies `d3c0009a22a41a9e604e8144b9badc5eca6a66e8`.
The following commit adds this receipt and the ZIP only.
[Decision and build revisions](decision.md) · [Walkthrough](guide.md)
· [Laboratory](laboratory.md) · [Defect review](upstream/issues.md)

Two independent pack operations produced identical bytes (`cmp` and
SHA-256). A concurrent devenv shell startup emitted a temporary file
warning; the pack command completed. A separate clean shell ran the full
reader verification. ZIP CRCs passed; all paths were unique, sorted,
relative and regular non-executable files. A separate fresh extraction
passed `sha256sum --quiet -c SHA256SUMS` and the standard-library verifier.
The inventory covers 1,920 synthetic evidence files, 23 scripts, eight
documents including the schema, README, revision and checksum list.
The manifest hashes everything except itself. The archive excludes
application binaries, worker builds, private reference materials,
browser profiles, printer instructions and deployment assets.

## Repeat

From the checkout, `PYTHON` must name the interpreter with the independent
readers. The verified environment used Python 3.13.18, cadquery-ocp-novtk
8.0.1.1.0 and lib3mf 2.5.0 with their native libraries. Enable assertions.

```sh
devenv shell -- just studio-check645 Part-Studio-M6.45.zip
```

Or, after checking the outer digest and extracting **only** into a new
empty directory, run there:

```sh
sha256sum --quiet -c SHA256SUMS
python3 -B scripts/offline645.py .
python3 -B scripts/offline645.py . --geometry
```

The last command reads stored STEP, Core 3MF and binary STL files from
both the browser and the CLI. Reconstructing the commands, producing new
exports or rerunning the browser requires a matching source checkout.
The extracted archive includes selected scripts for inspection. Links to
other milestones and this external receipt require the repository.

To repack at the recorded source, use
`devenv shell -- just studio-pack645 out/m6.45/evidence fresh.zip`.
An extracted `evidence` directory also works. The inventory is pinned;
use an unused filename. The ZIP uses fixed entry dates, permissions and
order. Compare with the recorded digest using the same Python/zlib.
A new browser run creates different project IDs, timing data and pictures.

**Release held.** Offline verification confirms the recorded results,
including missed timing targets and early heap growth. Keep this archive
local. The local demo builds live separately under `out/m6.45`.
