# Allocation visibility · keep the internal meter

**Yes, an existing wrapper can answer the live-count question on Dioxus
Web.** An application using `stats_alloc` can expose two numbers to a
browser driver with no additional server. Keep Studio's smaller meter:
it accounts only for successful allocations, including failed-realloc
semantics, and already serves the soak and optional short stack driver.
No profiler dependency belongs in the viewport.

## What is observable (2026-12-21)

* Pinned `dx --help` 0.7.10 (`57d6794`), local `dioxus-devtools`
  0.7.10 `src/lib.rs`, [published API](https://docs.rs/dioxus-devtools/),
  0.8.0-alpha.4 sources and
  [main](https://github.com/DioxusLabs/dioxus/blob/2f6dc6f6e2e9f166b36948c461da6a5ae1c7a21a/packages/devtools/src/lib.rs):
  connect, devserver messages, hot reload/patch and subsecond. Latest
  stable GitHub release v0.7.12. Found no supported live Rust heap
  counter or Web allocation-toolbar registration in these APIs or the
  main tree search for toolbar/inspector/profiler. No modification to dx.
  [Community devtools](https://github.com/dioxus-community/dioxus-devtools/tree/bdf2fef9cadabcf7082685b73b40edee9d5880f5)
  is an experimental log viewer (MIT, 2024).
  [dioxus-inspector](https://github.com/saiden-dev/dioxus-inspector) is a
  Desktop bridge. Rendering events and signal spans cannot identify all
  allocations or the owner of retained data.
* [Chrome Performance extensions](https://developer.chrome.com/docs/devtools/performance/extension)
  accept `performance.mark`/`measure` with `detail.devtools` for annotated
  tracks. They still require application data. Avoid recording an event
  per allocation. Logging inside an allocator risks re-entry; accumulating
  spans used to grow the page independently of the Rust heap
  ([evidence](../m3.5/memory.md)). Use the Web launcher without automatic
  tracing, collect scalar snapshots outside hooks, and keep bounded samples.
  DevTools Memory/CDP can separately inspect JS, DOM and WASM capacity.
* [stats_alloc 0.1.10](https://docs.rs/stats_alloc/0.1.10/src/stats_alloc/lib.rs.html)
  (MIT, 2022 release; repository last push 2024). App installs a wrapper
  around System. `bytes_allocated - bytes_deallocated` and
  `allocations - deallocations`, wrapping usize arithmetic on wasm32.
  Realloc already adjusts byte counters. Exact on successful requests in
  this single-thread test. SeqCst counters increment **before** delegation;
  failed requests can inflate results. Separate atomic reads do not give
  a consistent concurrent snapshot. No stacks. Verified build and runtime.
* [wasm-tracing-allocator 0.1.1](https://github.com/rustwasm/wasm-tracing-allocator)
  (MIT/Apache, 2019, archived) wraps the app allocator and calls imported
  JS hooks on every operation. `js/hooks.js` stores a live Map and stack
  strings and can dump tables. This adds cross-boundary calls and
  observer memory per live allocation. Would need local JS setup and a
  structured export for automation. No production use or runtime claim.
* [wasm-memprof](https://github.com/kateinoigakukun/wasm-memprof/tree/ecab678215b83e1c59d8e80967f96d03e9a62db6)
  (MIT, 2025 push): V8 wrapper, binary instrumentation, sampled stacks,
  `toPprof()` for automation, `downloadSnapshot()` and local `go tool
  pprof` for inspection. `sampleRate:1` increases observer cost. Requires
  named malloc/free-family functions. The Studio release removes names;
  Rust System hooks are not guaranteed to match C names even with names
  preserved. No allocator replacement, no verified interception here.
* [Talc 5.2](https://docs.rs/talc/) (MIT) has WASM support and built-in
  `allocation_count` and `allocated_bytes` (`src/base/counters.rs`).
  Strong option for apps already using it. Switching allocator would
  change the behavior being measured; still needs an app export and no
  automatic component stacks. [dhat](https://docs.rs/dhat/) is useful for
  native heap profiling with stacks and file output. Neither was run on
  this Web build. Only the two compared wrappers were runtime-qualified.

## Reproduce

With the root Web prerequisites, `npm ci` and `CHROME`, run `just
profile-viewport`. The shell creates a temporary application, copies
`crates/studio/src/memory.rs` unmodified, seeds dependency versions,
and builds three release binaries. No hooks in the plain build.
The [driver](../../scripts/probe425.mjs) writes JSON under the printed
directory. Serve its `dist/` on loopback with Python, open `/stats/`
or `/internal/`, and run in the DevTools console:

```js
const a = meter.snapshot();
meter.hold(4);
const b = meter.snapshot();
console.table([a, b, {bytes:b.bytes-a.bytes, blocks:b.blocks-a.blocks}]);
meter.hold(0);
```

In the [raw run](evidence/probe.json), both reported +16,384 bytes and
+4 blocks, then zero delta. Ten checkpoints at 20-render intervals were
identical across instruments: 17,518/136. After each ten mount/unmount
pairs, through 100 pairs: 18,390/138. The initial mounted-scope capacity
step then stayed flat. No mark/measure entries. The profile measures the
UI module's requested live layouts, excluding spare pages, allocator
metadata, worker, JS and GPU. Studio separately records history, caches,
DOM and post-GC page values. `soak35.mjs` supports short opt-in stack
captures; do not retain them in a long run.

Uncompressed bindgen WASM bytes: plain 738,789; internal 749,846;
stats 750,388 (includes probe exports). After 10k warmups, 20 batches
of 100k allocate/resize/free cycles had median/p95 ms of 3.65/4.20,
4.40/7.60 and 2.70/4.20 respectively. Fixed order, code generation,
JIT and concurrent build load confound timing; the apparent stats speedup
is not evidence of negative overhead. Do not mix profile timings with
release latency. No stack or component attribution inferred.
