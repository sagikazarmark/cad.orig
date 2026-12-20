# Studio compatibility: Firefox and Linux WebKit

Linux x86-64, 2026-12-20. Private research evidence. The checks use the
release Studio and the CAD worker over loopback HTTP. They exercise the
browser's default graphics settings under Xvfb.

|Browser and evidence|Observed graphics|Result|
|---|---|---|
|[Firefox 160.0.1](evidence/compat-firefox.json), geckodriver 0.37.1, headed|WebGL2, `llvmpipe, or similar`|Both passed: [enclosure lid](evidence/compat-firefox-enclosure.png), [left rack half](evidence/compat-firefox-nuc-rackmount.png), edits and downloads.|
|[Playwright WebKit 27.2](evidence/compat-webkit.json), Linux WPE, headless|WebGL2, masked `Apple GPU` string; acceleration unknown|Both rendered. Both failed the immediate selection screenshot check. Edits and downloads succeeded.|

Neither installation exposed `navigator.gpu`. Studio reported WebGL2
fallback on both. Firefox logged a Mesa DRI3 warning and a deprecation
warning for `WEBGL_debug_renderer_info`. These results cover the tested
Linux installations only. Safari, hardware acceleration and WebGPU remain
unverified by this script.

Both browsers reported 4,604 → 2,984 triangles for the enclosure and
30,832 → 27,696 for the rack after disabling ventilation. Download sizes
matched across browsers: 469 B JSON and 207,307 B STEP for the enclosure;
428 B JSON and 1,633,717 B STEP for the rack.

### WPE selection failure

The third draw reported the selected part. For three seconds the screenshots
still showed zero orange pixels and the same blue count as the initial draw.
The test then toggled **Edges**, triggering a fourth draw:

|Assembly selection|After selection|After toggling edges|Separate WebGL readback on selection|
|---|---|---|---|
|Lid|[0 orange pixels](evidence/compat-webkit-enclosure.png)|[72,262](evidence/compat-webkit-enclosure-edges.png)|73,747|
|Left rack half|[0 orange pixels](evidence/compat-webkit-nuc-rackmount.png)|[10,639](evidence/compat-webkit-nuc-rackmount-edges.png)|11,650|

The screenshots appear one draw behind. A separate page repeated the
selection and read the WebGL drawing buffer with `readPixels` immediately
after animation callbacks. That check sampled the whole buffer, before
presentation. It found the highlight on both models. Synchronous readback
can change timing. The cause of the discrepancy and the behavior on a
physical display remain unresolved. The script retains the failure and
continues through editing and downloads. The edited frame and downloads
confirm the new revision; the WPE screenshot alone cannot establish that
the latest geometry was presented.

Repeating both browsers after the conditional form changes in `8babf16`
gave the same outcomes: two Firefox passes and two WPE selection failures.

The WPE screenshots also show faint text on the light **View** selector
and vertically clipped preset text. These were visual observations.

## What the checks verify

[`compat1.mjs`](../../scripts/compat1.mjs) opens
`/studio/?model=enclosure&debug` and `/studio/?model=nuc-rackmount&debug`
in each browser. It waits for the worker and viewport to agree on a revision
with export enabled, then checks the following:

1. The requested model is active and its submitted mesh has triangles and
   uploaded bytes. The browser screenshot contains more than 1,000 blue or
   teal pixels inside the canvas, excluding the axes.
2. Clicking the lid or left rack half in **Assembly** must update the pressed
   button and the frame's selection. The canvas must gain over 500 orange pixels.
3. Clearing **Ventilation** changes the accepted revision and triangle count.
   The frame loses its selection, the orange count returns to baseline and
   the model remains visible.
4. The saved JSON parses and equals the edited manifest configuration. The
   full-assembly STEP download has the expected model and revision in its
   filename, matches the worker's byte count and contains the Part 21
   delimiters and a `MANIFOLD_SOLID_BREP` record.

These are browser checks. They don't validate STEP topology, exercise face
picking on the canvas or test every export format. Pixel counts depend on
the models' current colors, the default camera and the browser viewport.

## Reproduce

From the workspace root with the project toolchain, Node, Xvfb, Firefox,
geckodriver and a Playwright WebKit Linux launcher. The recorded run used
Node 24.22.2, npm Playwright 1.66.1 and the Nix `webkit-2370/pw_run.sh`
launcher. The launcher selects `minibrowser-wpe` in headless mode.

```sh
npm ci
sh scripts/ui.sh studio
sh scripts/worker.sh
export FIREFOX="$(command -v firefox)"
export GECKODRIVER="$(command -v geckodriver)"
# Set WEBKIT to the absolute path of pw_run.sh for a separate installation.
xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
```

The script starts its own loopback server and geckodriver on ephemeral
ports. Firefox runs with a temporary profile and download directory. WebKit
runs headless with Playwright's temporary downloads. Only screenshots and
JSON results are retained in `out/compat1` (override with `RESULTS`). Any
failed case sets a nonzero process exit code. The recorded run exited 1
for the two WPE selection failures.

An additional `GTK=1` run with the same Xvfb command selected the
Playwright headed Linux launcher. It exited before navigation because the
installed package contained only the WPE MiniBrowser. GTK is **blocked**;
the failed WPE screenshot assertions remain open. Linux WebKit results
do not establish Safari or Metal behaviour.
