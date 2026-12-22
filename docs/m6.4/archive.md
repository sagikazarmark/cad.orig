# Private evidence archive

[Part-Studio-M6.4.zip](../../Part-Studio-M6.4.zip) · 18,527,550 bytes ·
1,302 files · SHA-256:

```
208fab5e199540aa667b6e3bdb05d1077532154e468317b89c7c0859f50f8268
```

`SOURCE.txt` identifies d5752e10e057edeb9ea99a826852c231187d83a4.
See the [decision](decision.md) for executable revisions and checksums.
The commit adding this note and the ZIP only records evidence.

Verified before packing and with `just studio-artifact` after extraction
in a fresh temporary directory. Repeated extraction separately, checked
unique safe paths, ZIP CRCs, `sha256sum --quiet -c SHA256SUMS` and the
standard-library replay. To repeat from a clean extracted directory:

```
python3 -B scripts/offline64.py .
python3 -B scripts/offline64.py . --geometry
```

Use Python 3.13 with assertions enabled. The second invocation requires
cadquery-ocp-novtk 8.0.1.1.0 and lib3mf 2.5.0. It reads the stored
browser and CLI artifacts independently and compares geometry reports.
Rebuilding commands, running browsers and regenerating exports require
the matching checkout and toolchain. The `before`, `m625`, `m63` and
`m64` directories separate the adapter runs. `editor` contains the
M6.25 rerun of M6.2 exercises and `legacy` contains final M6.1 receipts.
Use `just studio-bundle DIR ARCHIVE` on that input layout for a new
archive; use a fresh filename. No application, worker, private owner
input, printer instructions or deployment files are included.

Keep the archive local. Stop at M6.4.
