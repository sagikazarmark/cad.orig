# Where the M2 UI bytes went

These are **M2 controls**, before any M2.5 production changes. The fresh
`78309fc` Studio and CAD assets reproduce the
[M2 inventory](../m2/evidence/perf/final.json): 11,612,480 bytes gzip-9,
including 4,480,158 for UI WASM. The increase from M1 was 3,034,495 bytes;
2,928,780 (96.5%) came from UI WASM. The rest is worker WASM (+61,126),
the separate stylesheet (+44,103), UI JS (+2,331), and HTML (−1,845).
Worker JS was unchanged.

**The largest measured increment is runtime schema validation.** With
features fixed across probes, the configured validator adds 1.52 MB
gzip over an interactive shell. Schemaform state/editing, rendering and
typed bindings also contribute. Graphics and CAD are expensive in absolute
terms but explain little of the growth. Test removing the WASM name
section and reducing repeated generic code first. There is no evidence here
that a single kit button links all of Schemaform, or that trimming the
application's direct default features will remove the validator.

| Studio checkpoint | Raw UI WASM | Gzip-9 | Change from previous rebuild |
|---|---:|---:|---:|
| M1 `bc13a41` | 6,122,431 | 1,551,013 | — |
| Form migration `9374003` | 17,310,083 | 4,162,011 | +2,610,998 |
| M2 `78309fc` | 18,627,110 | 4,480,158 | +318,147 |

About **89%** of the rebuilt UI growth was present immediately after
the migration. That checkpoint also changed Studio controls, validation
glue, the washer and some viewer code. Later work includes assembly and
the use of Dioform placements in Studio. The migration binary has the
validator and kit body groups but no `dioform` or `dioform_core` group,
even though Dioform was already in the Cargo graph for its Forms demo.
The M1 rebuild is 365 gzip bytes smaller than the
[archived M1 measurement](../m2/evidence/before/payload.json).
Comparing a retained copy with the archived SHA-256, I found identical
`name` sections and code lengths, different code bytes, and 2,944 fewer
data bytes in the rebuild. Rust source paths embedded in the data differ;
I did not isolate every byte. The recorded 1,551,378 remains the historical
baseline. The full Studio + CAD M2 inventory matches by SHA-256.

## What ships

| M2 directory | Raw WASM | Gzip-9 WASM | Raw directory | Gzip-9 directory |
|---|---:|---:|---:|---:|
| `studio` | 18,627,110 | 4,480,158 | 19,115,890 | 4,556,733 |
| `cad` | 25,133,542 | 7,052,067 | 25,151,243 | 7,055,747 |
| `forms` | 13,095,957 | 3,139,700 | 13,482,183 | 3,201,965 |
| `auto` | 5,749,859 | 1,441,496 | 5,937,728 | 1,472,258 |

Studio and CAD together account for 44,267,133 raw / 11,612,480 compressed
bytes. Including the two independent demos makes 63,687,044 / 16,286,703.
The [matrix](evidence/size/matrix.csv) counts the files actually requested
on each cold route separately. The `auto/?mesh` viewer runs without CAD;
its lab binary contains benchmark and optional CAD code. `forms/?washer`
uses the real combined Forms app, including the typed placement demo.
`studio/?model=washer&debug` uses the real editor, both GPU backends in
the binary and a separate worker. The worker-only path includes
`studio/engine-worker.js`, also counted on the Studio route.

### Chromium cold routes

All **780 measurements** passed (35 probes and four release cases, 20
shuffled rounds each). Times are median / p95 milliseconds on Chromium
157.0.8103.78, Ryzen 5 5500, SwiftShader WebGL2. Compilation is a separate
ArrayBuffer test. The last column ends at controls mounted, a CPU frame
submission, or the worker's OCCT coupon, as indicated.

| Route | Requested gzip-9 bytes | Compile | Ready |
|---|---:|---:|---:|
| Plain shell | 259,971 | 3.35 / 5.50 | 54.80 / 125.50 |
| Kit Button | 351,872 | 3.80 / 8.60 | 81.60 / 125.40 |
| Typed Dioform, plain | 408,434 | 5.40 / 9.00 | 73.20 / 109.90 |
| Schemaform core, before first Check | 2,108,867 | 14.30 / 25.90 | 118.70 / 218.90 |
| Plain schema renderer | 2,424,025 | 16.85 / 26.80 | 210.55 / 367.90 |
| Kit schema renderer | 2,652,397 | 17.55 / 39.30 | 197.85 / 386.60 |
| Forms, washer controls | 3,201,332 | 22.10 / 42.70 | 279.80 / 481.00 |
| Standalone viewer, frame | 1,470,961 | 12.95 / 25.10 | 267.35 / 418.90 |
| Studio, washer frame including CAD | 11,611,847 | 28.10 / 46.50 (UI) | 966.80 / 1,574.20 |
| Worker only, coupon | 7,056,571 | 44.90 / 69.70 | 350.65 / 578.20 |

Studio controls first appeared at 310.85 / 545.80 ms. The route skipped
633 gzip bytes of CLI, hydration and console snippets. It fetched both
WASM modules. Do not add worker timing or bytes to the Studio route.

## Reproduce

Use the M2 archive even if building from a later working tree. This requires
Git history, the pinned developer shell, Chromium, npm dependencies at the
repository root for Playwright, and a working M2 worker build. The first
block is only needed if the fresh `out/m25-base` build is absent. Start with
an empty destination. [baseline25.sh](../../scripts/baseline25.sh) automates
the baseline and requires exact M2 hashes. Inside `devenv shell`, from the
checkout root:

```sh
mkdir -p out/m25-base
git archive 78309fc | tar -xf - -C out/m25-base
(
  cd out/m25-base
  unset CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
  export CARGO_BUILD_JOBS=3 RAYON_NUM_THREADS=3
  npm ci
  ENGINE=podman sh scripts/worker.sh
  sh scripts/ui.sh studio forms auto
)
```

```sh
export CHROME="$(command -v chromium)"
python3 scripts/size25.py
node scripts/size25-assets.mjs
SMOKE=1 node scripts/size25-browser.mjs
node scripts/size25-browser.mjs
```

The [driver](../../scripts/size25.py) recreates the probe workspace and
distribution under `out/size25`, retaining its private Cargo target for
warm reruns. It copies the four release directories unchanged from
`out/m25-base/dist`. Keep the corresponding host and worker Cargo targets
for compiler identification. The [manifest](../../scripts/size25.toml)
adds one local package to an independent `git archive 78309fc`; the
driver checks that removing its lock entry restores the complete original
lock data. Each probe selects one package, one feature combination, resolver 2, Cargo
`--locked --release --target wasm32-unknown-unknown` (default release
profile: opt-level 3, 16 codegen units, default local thin LTO), followed
by `wasm-bindgen --target web` 0.2.130. No postprocessing. Rust 1.100.1
for every UI; the separate worker uses M2's pinned cross image and Rust
1.97.0 with the OCCT exception-handling sysroot. No UI/worker feature
unification or worker size experiments.

The [asset scanner](../../scripts/size25-assets.mjs) records bytes, SHA-256
and Node gzip level 9 independently for every HTML, CSS, JS (including
snippets) and WASM file. TypeScript declarations are excluded. It validates
the modules, counts sections including framing and measures the exact
whole-file gzip change from omitting only the `name` section. The custom
parser also reads the function name map and code body lengths. It groups
each body by the **first** demangled Rust crate path, accounting for imported
function indices. This is a raw code diagnostic: it cannot recover inlined
work, allocate generic wrappers to callers or predict compressed savings.

Two additional Studio WASM builds bracket the migration in separate Git
archives: `bc13a41` (M1) and `9374003` (after migration, before assembly).
Each uses its own `--locked` manifest. The driver checks every name, version,
source and checksum against the M2 pins. These are historical link
comparisons only; there is no mixing older UI code with the M2 worker.

## Controls

Every [fixture](../../scripts/size25.rs) runs Dioxus Web, reads live DOM
input, and writes the result back to the page. It uses the M2 Forms HTML
with the module name changed and exactly the same `app.css` even for
unstyled controls. `web-sys/Location` is held on throughout: without it
the plain `dioxus-web` 0.7.10 history provider failed to compile with
`document` and no `devtools` (`Window::location` unavailable). The kit
configuration enabled it transitively. The simple shell has an editable
field, Check button and output; `unused` enables the kit but uses the
same plain markup. Typed probes bind a string and an `f64` with Dioform's
stable `use_number` hook and gate the output on `begin_submission`.

The JSON probes use the same fixed-object Draft 2020-12 schema as the
form: required patterned code, bounded numeric length and no additional
properties. The JSON-only variant round trips the schema and data;
`resolve` prepares a registry and looks up a DOM-selected property by
pointer. Validator probes compile and validate actual instances. `configured`
chooses Draft 2020-12, the ordinary regex engine, format assertions off
and error iteration, approximating the Schemaform API choices; it omits
Schemaform's registry policy, custom keywords and limits. `core` compiles
a definition, creates a form, edits the first control and prepares a gated
submission. `render` and `kit` bind the same definition with built-in and
DaisyUI renderers respectively. The browser checks blocked and repaired
inputs, including both fields and the submitted JSON. A Cargo dependency
alone is insufficient evidence of runtime use.

### The kit and typed inputs

| Same shell unless stated | UI WASM gzip-9 | Comparison |
|---|---:|---|
| `shell`: minimal + web | 201,365 | base |
| `document` | 242,081 | +40,716 vs shell |
| `defaults`: Dioxus defaults, including document | 263,576 | +62,211 vs shell |
| `router`: defaults and router | 264,049 | +473 vs defaults |
| `unused`: dependency on kit | 280,457 | +79,092 vs shell |
| `button`: one working kit Button | 290,332 | +9,875 vs unused |
| `typed`: plain Dioform fields | 349,828 | +148,463 vs shell |
| `fields`: same form, kit InputFields | 527,419 | +177,591 vs typed |

`bc4656c` depends unconditionally on both Schemaform crates and enables
`dioxus-primitives/router`. Primitives and `dioxus-sdk-time` request
Dioxus defaults. Thus even `unused` builds the validator, router and
URL/IDNA dependencies and changes shared Dioxus and serde_json features.
But the `unused` and `button` body maps show no `jsonschema` or `schemaform`
groups. The `defaults` probe retains tracing and the document bridge;
`router` has little further effect. The small kit button delta is specific
to this control. The `fields` comparison also includes the changes to
features, metadata, feedback and binding code.

### Hold the dependency graph fixed

The `held-` builds intentionally enable unused dependencies. The driver
asserts equality of all target dependency versions and features except
the fixture's own switches. Cargo's unused-dependency warnings are expected.
This tests which paths survive dead-code elimination with the broader
feature set already in force.

| Runtime path | Natural gzip-9 | Held gzip-9 | Held comparison |
|---|---:|---:|---|
| Plain shell | 201,365 | 278,944 | base |
| Typed Dioform | 349,828 | 428,724 | +149,780 vs shell |
| Exact validator | 1,433,432 | 1,535,611 | +1,256,667 vs shell |
| Configured validator | 1,695,221 | 1,800,943 | +1,521,999 vs shell |
| Schemaform core | 2,050,221 | 2,157,564 | +356,621 vs configured |
| Schemaform Dioxus, plain | 2,363,095 | 2,434,994 | +277,430 vs core |
| Schemaform Dioxus, kit | 2,590,817 | 2,590,799 | +155,805 vs plain |

These are paired whole-module differences. Never add overlapping costs.
For example, the natural plain-to-kit gap includes changes to Dioxus and
other dependencies. Core versus configured changes the validation path
as well as adding definition, editing, findings and submission logic.
Neither is an isolated invoice for a crate. The held shell contains no
body group for `jsonschema` despite the full graph. The configured
validator alone adds about 1.52 MB gzip, dwarfing the rendering increments.

### Transitive dependencies

These are separate experiments using the natural feature graphs. All
regex probes compile and test the same pattern against browser input.

| Probe | WASM gzip-9 | Comparison |
|---|---:|---|
| `small`: regex/std | 331,806 | +130,441 vs shell |
| `perf`: std + perf | 454,316 | +122,510 vs small |
| `unicode`: std + unicode | 446,602 | +114,796 vs small |
| `regular`: regex defaults | 570,440 | +369,075 vs shell |
| `fancy`: fancy-regex defaults | 659,007 | +457,642 vs shell |
| `both` engines | 668,775 | +98,335 vs regular; +9,768 vs fancy |
| `json`: default serde_json round trip | 239,591 | +38,226 vs shell |
| `ordered`: preserve_order and float_roundtrip | 251,838 | +12,247 vs json |
| `decimal`: also arbitrary_precision | 241,031 | −10,807 vs ordered |
| `resolve`: referencing registry + lookup | 319,101 | +78,070 vs decimal, different operation |
| `validate`: jsonschema without defaults | 1,366,168 | +1,114,330 vs ordered, different operation |
| `exact`: same call with arbitrary-precision | 1,433,432 | +67,264 vs validate |

Unicode inflates the raw data section from 77,255 to 428,527 bytes in
the `small`/`unicode` pair. `perf` instead increases the `regex_automata`
body group from 73,672 to 251,613. The engines share regex-syntax and
regex-automata; adding their separate sizes would overstate the result.
Neither switch is exposed by Schemaform. Its jsonschema 0.65.0 pin already
disables defaults (no HTTP, file or IDNA feature) but requires
`arbitrary-precision`; the dependency requests both regex engines with
defaults. Setting a narrower feature list on a direct dependency cannot
subtract unified features. The JSON-only sign change also cautions against
attributing the whole validator to decimal handling.

### A change in the validator call site

The largest surprise was a difference between two ways to build the *same*
Draft 2020-12 validator. These variants have identical dependencies and
features. All accept `CD34` and report a pattern violation for `bad`.

| Construction and error path | Gzip-9 | Raw first-path `jsonschema` bodies |
|---|---:|---:|
| `exact`: `validator_for`, `validate` | 1,433,432 | 1,131,908 |
| `iterate`: `validator_for`, `iter_errors` | 1,433,328 | 1,131,732 |
| `draft`: `draft202012::new`, `validate` | 1,433,409 | 1,131,916 |
| `builder`: `draft202012::options().build`, `validate` | 1,697,499 | 2,087,265 |
| `pattern`: builder + explicit regex engine | 1,697,522 | 2,087,265 |
| `configured`: also disable formats and iterate errors | 1,695,221 | 2,090,421 |

`draft202012::new` itself calls `options().build` inside jsonschema.
Making that call in the consumer adds **264,090 gzip bytes**. The increase
persists after removing names (1,284,997 → 1,516,355). Grouping first-path
`jsonschema` function names after dropping a trailing `[n]`, the number of
names with multiple bodies rises from 19 to 1,522. These groups contain
898,530 raw bytes beyond the largest member of each group in `builder`,
against 13,352 in `draft`. This suggests repeated generic code generation
across crates. Only 23,960 of those `builder` bytes are byte-identical
copies within their group. Different instruction operands can reflect
different function indices or different behavior. No savings are inferred
from the names alone. Both engine specializations also remain visible in
Studio: of 468,869 raw bytes under `jsonschema::keywords::additional_properties`,
178,896 have `Compiled<fancy_regex…>` and 167,919 `Compiled<regex…>` paths.

Schemaform needs the builder to configure trusted retrieval, a registry,
custom keywords, pattern limits and format behavior. Replacing it with
`new` would lose those policies. The direct reproduction uses only
jsonschema and a Dioxus shell, and points first to build settings or the
validator dependency. I found no demonstrated size defect specific to the
three authorized upstream libraries.

### What survives linking?

The rebuilds grew from 3,649,346 to 11,665,115 raw code bytes, 506,000
to 1,283,600 data bytes and 1,903,603 to 5,576,921 `name` bytes (sections
including ID and length). Removing just `name` in memory
and re-gzipping changes M2 from 4,480,158 to **3,851,360** (−628,798,
14.0%). It would also have removed 229,919 bytes from the M1 rebuild. Even without
names the gap is 2,530,266 bytes. Keeping symbols separately for diagnosis
and testing cross-crate code generation are promising release experiments.
The scanner only validates the stripped binary structurally.

The Studio map attributes 2,115,083 raw body bytes to `jsonschema`,
442,059 to `schemaform`, 265,482 to `schemaform_dioxus`, 244,235 to the
kit and 171,237 / 104,164 to `dioform` / `dioform_core`. Naga goes from
931,094 to 940,126 and wgpu_core from 480,880 to 483,406. Large generic
groups such as `core`, `alloc`, `dioxus_core` and `hashbrown` also grow;
these values cannot be allocated to individual consumers by package name.

The inventory records **target normal dependencies** via `cargo tree -e
normal,no-proc-macro --target wasm32-unknown-unknown`, per invocation
including the selected root features. Duplicate counts are distinct
versions within one such graph; host builds, proc macros and dev dependencies
are excluded. The tree queries all use host Cargo against the archived
manifests, including the query for the separately compiled worker.
Studio uses one serde_json with `preserve_order`,
`float_roundtrip` and `arbitrary_precision` unified. CAD lacks the latter
and has no UI; Forms has no OCCT or wgpu. Schemaform requires num-bigint
0.5.1 while jsonschema and its fraction path use 0.4.8. Both versions
occur in the graph and two `num_bigint` crate hashes survive in Studio
(87,092 and 55,339 raw body bytes). Their APIs and uses differ; this
is no estimate of savings from unifying versions.

To trace which dependency requested each feature, run these from the
generated `out/size25` archive:

```sh
cargo tree --locked -p studio --target wasm32-unknown-unknown -e features -i dioxus
cargo tree --locked -p studio --target wasm32-unknown-unknown -e features -i jsonschema
cargo tree --locked -p studio --target wasm32-unknown-unknown -e normal,no-proc-macro -i regex
cargo tree --locked -p studio --target wasm32-unknown-unknown -e normal,no-proc-macro -d
```

## Startup protocol

The [browser runner](../../scripts/size25-browser.mjs) uses Chromium
headless, a 1280 × 800 viewport, WebGPU hidden and SwiftShader WebGL2
verified on the two canvas routes. Serial, seeded shuffled rounds; 20
samples per module, ordinary median and nearest-rank p95. Each navigation
gets a fresh browser context, with precompressed gzip-9 responses on
loopback and `Cache-Control: no-store`. The browser process and host
remain warm. This host also ran other milestone work; do not rank small
timing differences or infer hardware or WAN latency.

* `compileMs`: time awaiting `WebAssembly.compile` on the already fetched
  ArrayBuffer in a separate fresh context, before navigating to the app.
  This measures V8's initial compilation work; deferred JIT work can follow.
* `streamMs`: the UI's real `instantiateStreaming` call including remaining
  input, compilation and instantiation. `domMs` starts at navigation and
  ends when the controls or canvas first appear in the DOM. These overlap.
* `readyMs`: same DOM event for form probes and Forms. Most probes evaluate
  on click; only generated renderers compile the schema at mount. For the
  two viewers, first observed nonempty CPU frame submission (Studio also
  requires a matching accepted worker revision and export readiness).
  For worker-only, elapsed from constructing the module worker until the
  `ready` response to `start`, which requires a successful OCCT coupon.
  This excludes navigation, model generation and GPU work. No times here
  measure presentation. Browser assertions exercise each case after
  startup on the first round and verify request sets on every round.

The incremental compilation log is wall time for one Cargo invocation
and one bindgen pass per probe on the shared, partially populated target.
It is cache- and order-dependent. The [fresh M2 release log](evidence/baseline/build.log)
reported Cargo times of 6.46 s for CAD, 13.10 s for Studio, 6.00 s for Forms and 4.51 s
for the viewer, with dependencies cached. Use the independent browser
compilation samples to compare delivered modules.

## Evidence

* [Toolchain and lock](evidence/size/build.json) ·
  [Release identity](evidence/size/baseline.json) ·
  [Cargo features](evidence/size/features.txt) ·
  [Duplicate versions](evidence/size/duplicates.json)
* [Per-file inventory](evidence/size/assets.json) ·
  [WASM sections and body attribution](evidence/size/sections.json)
* [Browser checks, requests and individual timings](evidence/size/browser.json) ·
  [All variants, sizes and timing summaries](evidence/size/matrix.csv) ·
  [Incremental build times](evidence/size/incremental.json)
