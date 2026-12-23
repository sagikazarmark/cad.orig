# Local release rehearsal

The names and license grant require owner confirmation. No registry or
hosting credentials are needed. Work in a new disposable checkout of
this workspace, with separate Cargo, npm and browser profiles. Keep the
archive, logs, traces and device information private. Use synthetic data.

1. Record the source revision, compiler, host, adapter, node, dx,
   wasm-bindgen and Binaryen versions. Follow CONTRIBUTING. Run `just check`.
   Repeat `just test-features test doc` on Rust 1.97.0 and current stable
   using `RUSTUP_TOOLCHAIN` and independent targets. Check `rustc -Vv` and
   `cargo -Vv` inside each environment. Direct compiler binaries on PATH
   ignore rustup overrides; select distinct compiler paths in that case.
   `test-features`
   checks powersets one package at a time; missing wasm backends must fail.
2. With a complete local Cargo sparse cache (`cargo fetch --locked`),
   run `just rehearse`. It checks actual package tarballs and stages them
   in core → wgpu → facade order using a temporary local registry. It
   interrupts resolution after wgpu, checks the previous lock, retries,
   then builds and renders two version-only consumers. Save the logged
   temporary directory's tree and consumer lock. This exercises Cargo's
   local registry protocol; public ownership, index propagation, yanks,
   search and docs.rs remain separate checks. Inspect normalized manifests
   and checksums, verify every archived source and WASM notice. To check a
   repeat install against retained archives, set `VIEWPORT_ARCHIVES` to
   their absolute directory and run `python3 tests/registry.py` with the
   matching Cargo target and local index. Compare all three logged staged
   digests and both consumer locks. The rehearsal checks the pinned compiler
   by default; named channel overrides require rustup. Run Python checks
   with assertions enabled.
3. Use `just test-platform` on Vulkan and `WEBGPU=1 just browser` for
   software WebGPU. Verify actual adapter text. The GL harness can use
   hardware even with software flags. `FIREFOX=/absolute/path/to/firefox
   just firefox` requires geckodriver on PATH and a display. Use external
   timeouts for driver startup. Never claim a virtual display as physical.
4. On an otherwise idle machine, use new absolute filenames:

   ```sh
   just qualify smoke "$run/smoke.jsonl"
   just qualify stress "$run/stress.jsonl"
   FORCE_GC=0 just qualify stress "$run/natural.jsonl"
   FORCE_GC=0 QUALIFY_RELOAD=1 just qualify stress "$run/natural-reload.jsonl"
   just qualify hour "$run/hour.jsonl"
   just qualify motion "$run/motion.jsonl"
   just verify-trace "$run/motion.jsonl"
   just scale > "$run/scale.csv"
   just occlusion > "$run/occlusion.ppm"
   ```

   The Chromium traces use three WebGL views. The cancellation control
   defers adapter promises. The loss phase calls WEBGL_lose_context.
   The scene phase alternates placement and undo. Motion drives camera
   commands; its separate wheel test timestamps synthetic demand and the
   end of synchronous GL draw callbacks. Neither measures scanout. Compare
   uploads, listener counts, WASM capacity, retained JS and DOM nodes.
   Investigate sustained growth over 1%, recurring growth below that and
   paired regressions over 10%. Retain failed and partial runs separately.
   A passing smoke trace cannot substitute for qualification.

   `just test-traces` exercises the checker without a browser. Schema 5
   records navigation type and time origin, connected element count, tool
   visibility and a separate draw and heap checkpoint after each restore.
   The standard qualification path uses a fresh page. The reload control
   retains the earlier two-navigation pattern. An extra document remains a
   HOLD while the checker continues through later batches. Compare both
   traces with the same GC policy. A connected element count excludes text
   nodes; do not subtract it from Chromium's total to infer detached nodes.

   Hour checks require 60 full cycles with 15-second windows and one draw
   per linked view per edge change. Schema 5 records individual increments;
   schema 4 can check only window totals. Only the main view should draw during
   camera motion after restoration. Inspect any difference between camera
   commands and draws. Scheduled time excludes final frame waits and is
   capped at 15 seconds per window. The maximum timer gap, last action and
   frame-drain delay are checked separately. Compare the post-restore heap,
   post-motion idle and post-toggle idle independently. Rerun the
   same checks on archived schema 4 traces; restore and motion counts are
   combined in those rows. Keep original outcomes alongside reanalysis.
   Review initial changes, intermediate peaks, cross-phase growth, duration
   and paired idle trends even when activity counts match. Set
   `QUALIFY_RELOAD=0` or `1` when checking a saved schema 5 trace to require
   the intended navigation. Keep both failed and successful results.
5. On each physical machine run `just attended`, then open the printed
   loopback URL in a fresh browser profile. Create one blank record with
   `just blank-card > "$run/card.json"` per platform, backend and task.
   Test Safari/Metal separately on macOS, Firefox GL, Chromium WebGPU and
   GL. Verify OS refresh/VRR and hardware acceleration. Move between
   displays at different scale factors, resize, hide/show, orbit and
   select. Capture presentation separately; preserve raw traces privately.
   With consent, spend at least 30 minutes testing keyboard-only operation,
   assistive technology, high contrast, reduced motion, narrow touch,
   two-contact transitions, cancellation and recovery. Record observations,
   failure counts and recovery time without identifiers. Hash the raw trace.
   `just verify-card "$run/card.json" "$run/trace" "$revision"` checks
   integrity against the current bundle. A person reviews the content.

## Permission and rollback

Before any public release independently confirm names and confusing
variants, repository and canonical URL, controls on the registry accounts,
owners, inherited Rust/WGSL rights, third-party notices, current advisories,
verified CI runs, platform matrix and human review. Keep deployment disabled.
Archive checksums and a tested lock before each dependency step. In a
future separately authorized publication, stop after each crate until
the expected checksum resolves from a fresh client. On failure keep
consumers pinned to the previous set. Never replace published bytes.
An owner must decide whether to yank a broken release or issue a patch.
Restore the last reviewed static bundle if an authorized deployment ever
needs rollback. No credentials, uploads or production operations belong
in rehearsal.
