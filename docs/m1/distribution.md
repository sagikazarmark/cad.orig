# M1-15 · Distribution and replacement of OCCT

**Keep the CAD applications and design catalog private.** On 2026-12-20 we
changed one OCCT translation unit, relinked the baseline CLI and browser
worker, and observed the change in STEP exports from both. This narrows the
[M0.5 release blockers](../m0.5/distribution.md). We still lack a tested
source and rebuild package for an M1 release, clearance for parts of OCCT,
and permission for commercial use of the supplied rack adaptations.
This is an engineering review for a release decision. No artifacts were
published.

| Candidate | Decision |
|---|---|
| Standalone parameters/form and preview/viewport | First candidates for separate review. Their default WASM dependency graphs exclude the kernel and catalog. Remove private test/example inputs and settle project and dependency notices first. |
| CLI, native program with local CAD, or browser downloading a worker | Hold. Static OCCT is present even when generating an independent design. Treat delivery of the worker to a browser as distribution, including a lazy download. |
| Gauge, tray, rack and related outputs | Separate hold on design rights, including when viewed or exported without OCCT. A cleared kernel would leave this hold in place. |

## What the archive checks establish

* **Inputs.** All five [pins](../../scripts/occt.sha256) matched cached
  bytes and the [supplier's release API](https://api.github.com/repos/lzpel/cadrum/releases/tags/occt-8_0_2_rev0)
  (release 466878624, `immutable=false`). The two
  [tag](https://api.github.com/repos/lzpel/cadrum/git/ref/tags/occt-8_0_2_rev0)
  [references](https://api.github.com/repos/Open-Cascade-SAS/OCCT/git/ref/tags/V8_0_2)
  still resolve to the commits below. The hashes detect drift after review;
  supplier metadata alone cannot authenticate a build.
* **Provisioning.** Repeated offline Linux x86-64 and wasm32 extraction
  through the [shared verifier](../../scripts/occt.sh). Both wrappers rejected
  deliberately corrupted scratch copies. The two mismatch lines in the
  [run log](evidence/distribution.txt) are expected. The other three targets
  received digest checks only. Keep using `scripts/verified.sh` for native
  CAD commands and `sh scripts/worker.sh` for the worker. Plain Cargo permits
  cadrum's separate downloader. See [cache and SDK instructions](../m0.5/distribution.md#reproduce-from-the-repository-root).
* **Source.** Started with [OCCT V8_0_2](https://github.com/Open-Cascade-SAS/OCCT/tree/83f9abe9477af36e4ca218e1468068aed052779f).
  Verified the source tarball, packaged cadrum 0.9.3 `build.rs` and three
  patches against [prior hashes](../m0.5/evidence/distribution.txt).
  Replayed the [supplier patch functions](https://github.com/lzpel/cadrum/blob/1a6166bf3946f6befd3e052c4acc8c89d64c1f5b/build.rs#L322-L435)
  without running CMake. Both archives gave the same paths and contents for
  all 26 changes, normalizing only generated stub timestamps: 21 stubs,
  three modeling fixes, a signal flag and STEP material handling. Both
  shipped license files matched. For each target 7,133 installed headers
  matched upstream by basename and SHA-256; `Standard_Version.hxx` matched
  the [template](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/adm/templates/Standard_Version.hxx.in)
  with 8.0.2, empty development suffix and observed date 2026-12-02.
* **Static objects.** For each of 19 `libTK*.a` archives on each target,
  the complete ordered member payload (`ar p`, excluding archive headers
  and index) occurred in the corresponding compiled `libcadrum*.rlib`.
  This connects the prebuilt objects to the Rust link inputs. It cannot
  establish which objects survived dead-code elimination or prove those
  objects were compiled from the reconstructed source. The pruned 26-file
  directory alone is insufficient corresponding source.

## Relink experiment

The [probe](../../scripts/m1-relink.sh) uses application entry points from
`0091218` and trusted, already compiled dependencies from the isolated M0.5
build. This fixes the test inputs while the M1 APIs change. It compiles
[APIHeaderSection_MakeHeader.cxx](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/DataExchange/TKDESTEP/APIHeaderSection/APIHeaderSection_MakeHeader.cxx#L144)
with a dated change to `FILE_DESCRIPTION`, replaces its `.o`/`.obj` in
scratch copies of the Rust archives and links each application twice.
The [browser test](../../scripts/m1-relink.mjs) serves fresh bindgen glue
and WASM on loopback and runs each version in its own module worker.

| Export | Result with replacement |
|---|---|
| Linux x86-64 CLI, NUC7 0.30 mm | 58,312 characters; 17 faces, 1,744 triangles, 32,999.772374 mm³ |
| Chromium 157 WASM `Job`, same gauge | 58,312 characters |
| Chromium 157 WASM `smoke()` | 25,967 characters |

Each STEP text equaled its own control after the single substitution
`Open CASCADE Model` → `M1 RELINKED Kernel`. The CLI and WASM hashes changed;
regenerated JS matched. An initial native attempt left the original
archive on Rust's transitive search path and exported the old description.
Exclude that archive and check runtime behavior. Rust 1.100.1 also rejected
old 1.99.1 dependencies. On WASM the procedural macros needed the Cargo
package environment. These failures matter to anyone supplying objects.

**Repeat privately from the root.** Use the [baseline build environment](../m0.5/compatibility.md#reproduce),
Playwright, Chromium (`CHROME`), Bash, GNU binutils, Python 3, Node 24,
the pinned worker image already present in Podman and all five cached
archives. The argument is a trusted, isolated `target` from verified release
builds of `cad-cli` and `cad-worker` at `0091218` (host Rust 1.100.1,
image Rust 1.97.0, single dependency variant per direct crate). It contains
proc macros that run on the host. An arbitrary target with several builds
is unsuitable. The test only reads these inputs and writes a new private
`out/m1-dist/run.*` tree, including generated gauge files.

```sh
mkdir -p out/m1-dist
curl -fsSL https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/V8_0_2.tar.gz \
  -o out/m1-dist/V8_0_2.tar.gz
bash scripts/m1-relink.sh out/isolated05/target
```

The script checks hashes before extraction or executing supplier patch
code. It uses the baseline provisioning scripts, unchanged at review.
It reuses the C++ bridge, toolchain and remaining objects. **Untested:**
full kernel rebuild, new M1 application relink, general ABI changes, desktop
packaging, other platforms and a clean recipient machine. The observed hashes
identify this run; direct `rustc` controls need not match Cargo release bytes.

## What a release would still require

1. **Resolve conflicting terms first.** Both targets include commercial
   notices in four installed TKGeomBase headers and compiled members for
   `GeomConvert_CurveToAnaCurve`, `GeomConvert_SurfToAnaSurf`,
   `Geom2dConvert_ApproxArcsSegments` and `Geom2dConvert_PPoint`.
   All eight corresponding upstream files carry the
   [restriction on third-party supply](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/ModelingData/TKGeomBase/GeomConvert/GeomConvert_CurveToAnaCurve.cxx#L3-L15).
   [OCCT's answer](https://github.com/Open-Cascade-SAS/OCCT/issues/1564#issuecomment-7455876539)
   addresses DLLs/shared libraries and unmodified algorithms; direct header
   use remains under review. The [source question](https://github.com/Open-Cascade-SAS/OCCT/issues/1564#issuecomment-7456504299)
   remained unanswered. Obtain written coverage for modified static native
   and WASM artifacts, headers and corresponding source, or separate terms.
2. **Preserve notices and user rights.** Review [LGPL 2.1 §§1–6](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/LICENSE_LGPL_21.txt),
   the [header exception](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/OCCT_LGPL_EXCEPTION.txt)
   and [upstream static-link warning](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/adm/cmake/OpenCASCADELicense.cmake#L17-L33)
   with counsel. Supply both texts and copyrights, prominently identify
   Open CASCADE Technology and LGPL coverage with every copy and in
   supporting docs, and include OCCT in any runtime copyright display
   with a pointer to the license. Permit modification for the customer's own use
   and reverse engineering to debug those modifications. The exception
   concerns header material in object code; the static kernel still needs
   a §6 route. Check §2 change notices and dates file by file, including
   two emptied stubs (`OSD_WNT`, `XCAFPrs_Texture`) missing original headers.
3. **Prove a complete rebuild.** Prefer §6(a) materials with equivalent
   access alongside downloads under §§4/6(d). Preserve exact unpruned
   modified library sources, interfaces, change history, build/install
   scripts, toolchain inputs, complete application source or linkable
   objects, data and utilities for each target. Rebuild under controlled
   inputs or obtain auditable supplier provenance; avoid applying changes
   twice. Include bridge generation, Rust locks and target flags, the
   [legacy-EH SDK build](https://github.com/lzpel/cadrum/blob/1a6166bf3946f6befd3e052c4acc8c89d64c1f5b/docker/Dockerfile_wasm32-unknown-unknown),
   bindgen and local hosting instructions. Test a recipient rebuilding
   changed OCCT and both M1 programs without our caches or signing keys,
   through export and replacement of cached web files. Preserve production
   verification and provide a separate local source path. A desktop
   shared-library alternative would need actual compatible replacement
   under §6(b), including any signing restrictions.
4. **Account for bundled code.** The two files in `share/doc/opencascade`
   do not contain all embedded notices. Retain the full notices for
   [Delabella MIT](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/ModelingAlgorithms/TKMesh/BRepMesh/delabella.cpp),
   [Lucent strtod](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/FoundationClasses/TKernel/Standard/Standard_Strtod.cxx)
   (including in supporting documentation),
   [Unicode v3](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/FoundationClasses/TKernel/NCollection/NCollection_UtfIterator.lxx),
   [FlexLexer](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/FoundationClasses/TKernel/FlexLexer/FlexLexer.h)
   and [RINA attribution](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/FoundationClasses/TKernel/Message/Message_Algorithm.cxx);
   check the [Bison skeleton exception](https://github.com/Open-Cascade-SAS/OCCT/blob/V8_0_2/src/DataExchange/TKDESTEP/StepFile/step.tab.cxx#L14-L44).
   Audit native runtime packaging and the [four WASM runtime archives](../m0.5/evidence/distribution.txt):
   [LLVM](https://github.com/llvm/llvm-project/blob/4434dabb69916856b824f68a64b029c67175e532/libcxx/LICENSE.TXT)
   libc++, libc++abi and unwind (Apache-2.0 with LLVM exceptions), and
   [wasi-libc](https://github.com/WebAssembly/wasi-libc/blob/161b3195fc2558d2b1ba3eb9ffae3b2b47407623/LICENSE)
   including musl, cloudlibc, FTS and allocator terms. Check builtins,
   fonts, data, generated JS and installer contents against actual shipped
   files. This targeted review leaves a complete notice bundle outstanding.

## Separate OCCT-free packages

[M1 inventory](evidence/distribution-licenses.tsv), generated with
`python3 scripts/m1-licenses.py` on a development snapshot, Cargo.lock SHA-256
`88cb106690c530608df8e266f47bcd3cc5f1532985adbe186848bb6aa936fda8`.
Counts include local crates and build dependencies, default features,
WASM except for C. Rerun on the final manifests and each packaged feature
set. These declarations include more than the objects in the final link.

| Graph | Packages | Boundary |
|---|---:|---|
| F `dioxus-parameters` | 115 | `parameters`, schema, Dioxus and CSS; no generators or kernel |
| V `dioxus-viewport` | 153 | `preview`, `view-wgpu`, WGSL and Dioxus; no generators or kernel |
| G `generators` | 24 | Kernel off by default; rack schemas, presets and identifiers still design-specific |
| S `studio` | 166 | UI includes F, V, G and the web runtime. OCCT arrives separately via [the worker](../../web/engine-worker.js). |
| W `cad-worker` / C `cad-cli` | 105 / 124 | Both enable kernel generation and pull `cad-kit`, model and cadrum |

Package F and V independently, with explicit file lists, approved licenses
for local crates (currently undeclared), synthetic schemas and meshes,
and no worker fetch, model catalog, generated bundles, private screenshots
or fixtures. Replace the v2 `include_bytes!` in `preview` tests and the
picking example before standalone packaging. Inspect `cargo package --list`,
build and test extracted packages without OCCT or fixtures, check the
compiled assets and browser requests, and collect notices. An independent
enclosure demo would also need a catalog stripped of rack/gauge material.

Review MIT copyrights (including cadrum and Schemars), selected dual-license
terms for Dioxus/wgpu/Serde, Apache NOTICE files, BSD conditions and
`unicode-ident`'s additional Unicode terms. M1 adds [zip 4.6.1](https://docs.rs/crate/zip/4.6.1/source/LICENSE)
(MIT; separate test data caveat), flate2 and
[zlib-rs](https://docs.rs/crate/zlib-rs/0.6.10/source/LICENSE) (Zlib;
keep source notices and mark alterations). `cargo tree -i` traces
`webpki-roots` and `aws-lc-sys` through cadrum's build dependency `minreq`
on W. Review those terms if bundling build inputs.

## Design attribution and limits

Private inspection of `NUC-rackmount-v3.4.zip` (30 entries; SHA-256
`28ec4724c65b35ed5650e3ffd57a0f583208c343ada9751763819352e9168a0d`)
found the adaptation notice in `README.md` §Rebuild and attribution,
the original blank STEP used by `mount.py`, and `project.py` metadata.
Both A1 projects, including the fit-only project, name Mauker and model
770165 in `3D/3dmodel.model` and set `License` to `BY-NC-SA`. The README
applies the same terms to the adaptations and credits Mixmeister's slim
NUC mount as a dimensional reference. No separate software grant was
identified for the supplied scripts.

Credit **Mauker, [19-inch Modular Rack Mount Blanks](https://makerworld.com/en/models/770165)**.
The author's current listing links [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode.en);
the archive uses the unversioned shorthand. Preserve the v3.4 change
history (open face, braced trays, rounded guides, stops, vents and holes)
and record further Rust reconstruction and parameter changes. Retain
attributions, supplied notices, source and license links, indicate changes,
respect noncommercial scope and ShareAlike for shared adaptations, and
avoid downstream restrictions. Confirm exact grants and adaptation scope
before any sharing, including manufacturing, commercial hosting or sales.

Keep the [separate v2 gauge](../m0/notices.md), v3.4 inputs, adapted recipes,
presets, images, meshes, STEP, 3MF and bundles private. Reconstructing
geometry in Rust or omitting the original blank from an export does not
establish independent rights. Obtain separate permissions or replace
restricted designs with independently cleared examples. Assess software,
designs and each export separately. Before any authorized sharing, check
that attribution travels with individual exports and bundles, even if a
format needs a sidecar. A catalog description alone can be lost on export.
