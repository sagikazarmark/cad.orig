# M1 browser baseline and Linux WebKit investigation

Private local evidence, 2026-12-20, Linux x86-64. Starting commit
`bc13a41551fd8d6a239ae3e84d3fa26e6395305d`. I copied the existing release
with `cp -r dist out/m2-before-dist` before running the browser checks.
Every Studio and CAD entry in the [M1 inventory](../m1/evidence/payload.json)
matched by SHA-256, byte count and gzip size. The [new inventory](evidence/before/payload.json)
also includes `/forms/`. No rebuild, deployment or external model service
was involved.

## Results on the unchanged release

| Browser | Renderer | Result |
|---|---|---|
| Chromium 157.0.8103.78, headless | WebGPU, Google SwiftShader | [Studio passed](evidence/before/browser.json): four catalog entries, invalid drafts, imports, pending export suppression, three linked cameras, picking, visibility, remount, small screens and downloads. |
| Chromium 157.0.8103.78, headless | `navigator.gpu` hidden | [Planner passed](evidence/before/forms.json): eight groups including drafts, keyboard, disabled/hidden fields, nested arrays, reorder, presets, reset and 320 px layout. No worker or canvas. |
| Firefox 160.0.1, geckodriver 0.37.1, headed under Xvfb | WebGL2, `llvmpipe, or similar` | [Both models passed](evidence/before/compat-firefox.json). Mesa warned about DRI3; Firefox warned about `WEBGL_debug_renderer_info` deprecation. |
| Playwright WebKit 27.2, Linux WPE, headless | WebGL2, masked `Apple GPU` string | [Both selections failed](evidence/before/compat-webkit.json); edits and JSON/STEP checks passed. `compat1.mjs` exited 1. |

These are functional runs. Hardware graphics, physical presentation, Safari
and GTK were not tested. No timing comparison is inferred from concurrent
runs. Generated CAD downloads stay under ignored `out/`.

**Chromium before screenshots:** [rack](evidence/before/rack.png),
[enclosure](evidence/before/enclosure.png), [three views](evidence/before/multi.png),
[phone](evidence/before/mobile.png), [gauge](evidence/before/nuc-gauge.png),
[washer](evidence/before/washer.png), [dark washer](evidence/before/washer-dark.png),
[planner](evidence/before/forms.png), [320 px planner](evidence/before/forms-mobile.png).
Studio desktop captures are 1440 × 900. The gauge and dark washer were fresh
`/studio/?model=…&debug` navigations, clicking `#theme` on the washer.
The light washer is from `test1` after earlier view changes; it retains
perspective and has edges off. The phone shot uses a 390 × 844 viewport
with full-page capture.

## Transfer sizes

Bytes, gzip level 9 per file, `mtime=0`. The Studio + CAD release totals
**8,577,985 gzip bytes**. The planner is a separate entry point.

| Resource | gzip bytes |
|---|---:|
| Studio HTML including inline CSS | 2,189 |
| Studio WASM | 1,551,378 |
| Studio JS glue including five snippets | 28,973 |
| `studio/engine-worker.js` | 824 |
| CAD worker JS | 3,680 |
| CAD worker WASM | 6,990,941 |
| Forms HTML including inline CSS | 823 |
| Forms WASM | 344,422 |
| Forms JS glue including five snippets | 14,703 |

M1 has no separate stylesheet request. For CSS-only comparisons, extracting
the bytes inside `<style>` from each HTML yields 1,883 gzip bytes for
Studio and 593 for Forms. `crates/dioxus-parameters/src/form.css` at M1
is 4,061 raw bytes (1,243 gzip), present verbatim once in each UI WASM.
These standalone CSS estimates overlap the HTML and WASM rows.

## One-frame lag in WPE screenshots

The [M1 discrepancy](../m1/compatibility.md) reproduced with identical counts.
The pressed button and reported hit changed, but for three seconds the
canvas screenshot retained the initial blue pixels. In a separate page
the WebGL buffer already contained orange pixels immediately after drawing.
That readback includes the whole buffer; the screenshot counts exclude
the border and axes.

| Selection | Unmodified draw 3 | Draw 4 after Edges | Buffer readback | Scratch preserve, draw 3 |
|---|---:|---:|---:|---:|
| Lid | [0](evidence/before/compat-webkit-enclosure.png) | [72,262](evidence/before/compat-webkit-enclosure-edges.png) | 73,747 | [72,262](evidence/before/webkit-preserve-enclosure.png) |
| Left rack half | [0](evidence/before/compat-webkit-nuc-rackmount.png) | 10,639 | 11,650 | [10,639](evidence/before/webkit-preserve-rack.png) |

### Isolation

The [color probe](evidence/before/webkit-color-probe.json) uses an 80 × 80
WebGL2 canvas and an adjacent CSS swatch. On each animation frame it sets
both to the same solid color, waits for another animation frame and 120 ms,
then samples each center pixel in a Playwright screenshot. No WASM,
Dioxus, wgpu, worker or selection logic runs in this probe.

| Context / action | Four successive screenshot colors |
|---|---|
| CSS control | red, green, blue, yellow |
| WebGL2, `antialias:false`, default buffer discard | white, red, green, blue |
| Same, with `flush`, `finish`, one-pixel readback, extra RAF or second clear in same frame | white, red, green, blue |
| Same, with `preserveDrawingBuffer:true` | red, green, blue, yellow |
| Antialias enabled, or redraw in next frame | red, green, blue, yellow |

This localizes the lag to WPE's WebGL presentation or screenshot path
for this context configuration. The precise internal buffer swap and
physical display behavior remain unverified. Waiting for more frames
without drawing did not correct the capture.

### Scratch experiments on the M1 release

`wgpu-hal` 26.0.6 `src/gles/web.rs` first requests WebGL2 with
`antialias:false`. In a scratch copy of `compat1.mjs` I ran only WPE
and injected this before navigation, leaving all checks unchanged:

```js
await page.addInitScript(() => {
  const get = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function(type, attrs) {
    if (type === 'webgl2')
      return get.call(this, type, {...attrs, preserveDrawingBuffer: true});
    return get.apply(this, arguments);
  };
});
```

Both [preserve](evidence/before/webkit-preserve.json) and a separate
[antialias](evidence/before/webkit-antialias.json) experiment passed the
original screenshot, edit and download checks on both models. Neither
needed the fourth draw. Prefer preserving the buffer for affected WebGL2
contexts: it retains wgpu's antialias choice and avoids redundant draws.

I also [tested pre-creation](evidence/before/webkit-precreate.json) by
intercepting the first GL request per Linux WebKit canvas, calling the
native getter with the options above, then forwarding
wgpu's original request unchanged. All three canvases returned the identical
context on both calls. Across five lid select/clear cycles and a resize
from 1440 × 900 to 1550 × 1024, each selected view showed over 500 orange
pixels and each cleared view showed zero. Selection and clearing uploaded
zero mesh bytes.

## M2 implementation and integrated results

**All four browser/model combinations passed** on the rebuilt Studio
[release files](evidence/compat/sha256.json). This run used the Rust
workaround without injection, readback or an extra Edges click.
Both Linux browsers used WebGL2 with `antialias:false` and no
`navigator.gpu`. Orange pixel counts below are from draw 3.

| Browser and raw report | `preserveDrawingBuffer` | Lid | Left rack half | Three-view resize, CSS viewport |
|---|---|---:|---:|---|
| [WPE 27.2](evidence/compat/compat-webkit.json), masked `Apple GPU` | true | [76,378](evidence/compat/compat-webkit-enclosure.png) | [11,359](evidence/compat/compat-webkit-nuc-rackmount.png) | [1280 × 800 → 1500 × 1024](evidence/compat/compat-webkit-enclosure-resized.png) |
| [Firefox 160.0.1](evidence/compat/compat-firefox.json), `llvmpipe, or similar` | false | [105,817](evidence/compat/compat-firefox-enclosure.png) | [17,115](evidence/compat/compat-firefox-nuc-rackmount.png) | [1280 × 875 → 1500 × 939](evidence/compat/compat-firefox-enclosure-resized.png) |

Both browsers loaded `./app.css` and exercised `/ventilation`. Turning
ventilation off cleared the selection and changed the enclosure from
4,604 to 2,984 triangles and the rack from 30,832 to 27,696. The saved
JSON matched the edited configuration. The assembly STEP checks passed
at 207,307 and 1,633,717 bytes respectively. Firefox emitted the same Mesa
DRI3 and renderer-info warnings as M1. These runs cover Linux WebGL2;
Safari, Metal and physical presentation remain unverified.

In the [historical renderer](../viewport.md#historical-checkouts),
`Web::connect` (`crates/view-wgpu/src/web.rs`) pre-creates the
WebGL2 context **before** wgpu's `create_surface` on affected canvases.
The first request sets `antialias:false` and `preserveDrawingBuffer:true`;
subsequent requests reuse that context. If pre-creation fails, wgpu still
tries its normal options. WebGPU never calls the workaround.

Buffer retention can cost memory and bandwidth. The GL branch only requests
it when `navigator.platform` starts with `Linux` and `navigator.vendor` is
`Apple Computer, Inc.`. WPE reports a macOS Safari user agent, so matching
the UA alone would be misleading. This heuristic may include other Linux
WebKit ports with the same identifiers; it excludes the tested Firefox
and Chromium profiles and ordinary macOS/iOS Safari platforms. Revisit
when the Linux WebKit build changes.

[`compat1.mjs`](../../scripts/compat1.mjs) accepts both the M1 `ventilation`
and Schemaform `/ventilation` native checkboxes. It waits for the form,
enabled export, matching accepted and drawn revisions, the sized canvas
and loaded stylesheets. The migrated form requires a stylesheet link.
On timeout the report retains the last observed readiness state. After
the first GL frame, the script records the actual context attributes and
platform/vendor. It checks the checkbox state before and after the edit
in addition to the original pixel, geometry, JSON and STEP assertions.
The [loopback server](../../scripts/browser05.mjs) serves CSS as `text/css`.

The additional enclosure test switches to three views after the ventilation
edit and STEP download. It selects the lid, resizes the window, clears
selection and clicks the center of the top canvas. It checks all three
backing stores against layout size × device pixel ratio and waits for a new
draw at changed dimensions on each canvas. Both browsers showed over 500
orange pixels per view before and after the resize, then zero after Clear.
The narrowest margin was 532 pixels on WPE's initial front view. The
top-view click selected the lid and all three views reported the same
revision-local hit (part 1, instance 1, face 31). Selection, resizing,
clearing and picking retained revision 2 and reported zero mesh bytes
uploaded on each sampled frame.

Formatting, Node syntax and strict WASM release Clippy passed for WebGL,
WebGPU and both features together. To repeat the integrated checks from
the repository root, use the current scripts and `dist/` with `FIREFOX`,
`GECKODRIVER` and `WEBKIT` set as below. The recorded run used the local
shortcut `devenv shell -- env RESULTS=out/m2-compat-multi bash out/m2-before/launch compat node scripts/compat1.mjs`.

```bash
devenv shell -- cargo fmt --check -p view-wgpu
devenv shell -- node --check scripts/compat1.mjs
for features in webgl webgpu webgpu,webgl; do
  devenv shell -- cargo clippy --locked --release --target wasm32-unknown-unknown \
    -p view-wgpu --no-default-features --features "$features" -- -D warnings
done
RESULTS=out/compat2 devenv shell -- /nix/store/*-xvfb-run-*/bin/xvfb-run \
  -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
```

## Replay the preserved M1 release

Run in `devenv shell` at the project root (Node 24.22.3, Playwright 1.66.1,
pngjs 7.0.0). The browser executables were outside the shell's `PATH`.
The isolated `out/m2-before/` contains a `dist` symlink to the saved copy,
copied `node_modules`, and `browser05`, `test1`, `forms1`, `compat1` and
`bench1` scripts checked byte-for-byte against `bc13a415`. Always choose
fresh result directories. Use the software flags only for local tests.

```bash
cd out/m2-before
export CHROME="$(ls /nix/store/*-chromium-157*/bin/chromium | head -1)"
swift="$(ls /nix/store/*-chromium-unwrapped-157*/libexec/chromium/vk_swiftshader_icd.json | head -1)"
SOFTWARE=1 VK_DRIVER_FILES="$swift" VK_ICD_FILENAMES="$swift" RESULTS=repeat-studio node scripts/test1.mjs
SOFTWARE=1 VK_DRIVER_FILES="$swift" VK_ICD_FILENAMES="$swift" RESULTS=repeat-forms node scripts/forms1.mjs

export FIREFOX="$(ls /nix/store/*-firefox-160*/bin/firefox | head -1)"
export GECKODRIVER="$(ls /nix/store/*-geckodriver-*/bin/geckodriver | head -1)"
export WEBKIT="$(ls /nix/store/*-playwright-browsers/webkit-2370/pw_run.sh | head -1)"
RESULTS=repeat-compat /nix/store/*-xvfb-run-*/bin/xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
```

Local scratch shortcuts from the repository root, including the investigation:

```bash
devenv shell -- bash -c 'cd out/m2-before && RESULTS=repeat-studio bash launch chromium node scripts/test1.mjs'
devenv shell -- bash -c 'cd out/m2-before && RESULTS=repeat-forms bash launch chromium node scripts/forms1.mjs'
devenv shell -- bash -c 'cd out/m2-before && RESULTS=repeat-compat bash launch compat node scripts/compat1.mjs'
devenv shell -- bash -c 'cd out/m2-before && FILE=repeat-probe.json bash launch compat node probe.mjs'
devenv shell -- bash -c 'cd out/m2-before && RESULTS=repeat-preserve TEST_OPT=preserveDrawingBuffer bash launch compat node scripts/fix.mjs'
devenv shell -- bash -c 'cd out/m2-before && FILE=repeat-sequence.json bash launch compat node sequence.mjs'
```
