# M5S · retain IDB transaction bridge

Review 2026-12-21, Dioxus 0.7.10. Checked the crates.io sparse index,
release archives (Cargo.toml, src) and API surfaces. No new dependency
in the application. Versions/maintenance signals are release observations,
not commitments by maintainers.

* [SDK 0.7.0](https://docs.rs/dioxus-sdk-storage/0.7.0/) and
  [0.8.0-alpha.4](https://docs.rs/dioxus-sdk-storage/0.8.0-alpha.4/)
  (DioxusLabs/sdk, MIT OR Apache-2.0): client_storage/web.rs uses Web
  Storage; native file and in-memory backings don't supply an IndexedDB
  transaction. The alpha pins its own Dioxus series. Skip.
* [client-storage 0.0.3](https://docs.rs/dioxus-client-storage/0.0.3/)
  storage.rs offers local/session and optional IndexedDB via
  [dioxus-indexeddb 0.0.3](https://docs.rs/dioxus-indexeddb/0.0.3/).
  Both MIT OR Apache-2.0, same eftech93 repo, depend on Dioxus 0.6.
  Hooks return collections. In transaction.rs a collection gets the
  database, and collection.rs opens new transactions per method. `put`
  also passes no explicit key. **Reject**: actual abort left the write
  visible twice. [Isolated build and report](upstream/abort.md).
* [idb 0.6.5](https://docs.rs/idb/0.6.5/) (devashishdxt/idb,
  MIT/Apache-2.0) supports explicit requests, multi-store transactions,
  abort and completion. Chromium 157 WASM control: on a fresh auto-created
  out-of-line-key store, await get, await put on the same transaction,
  abort and await abort; a new read correctly returned absent. After that
  read and a 40 ms timer the same store rejected a further get. No unrelated
  awaits inside a write. database.rs uses `transaction_with_str_sequence_and_mode`
  without durability options. Cannot substitute this directly.
* Locked web-sys exposes `transaction_with_str_sequence_and_mode_and_options`.
  A full binding adapter needs retained handlers, abort/complete/error
  ordering, blocked-open cleanup, synchronous success continuations and
  mapping damaged JS values. No full Rust replacement qualified. Keep the
  tested `Library` implementation and Rust controller. Neither rejected
  hook graph enters the binary; the standalone proof is not an app size
  estimate.

## Runtime inventory

`git ls-files 'web/*.js' 'crates/*.js' | xargs wc -l`: 5 files, 349 →
315 lines. Studio's wasm-bindgen module store.js 135 → 101 (IDB open,
upgrade, list/load, compare/write/delete and errors). Moved Web Crypto IDs,
history, focus next frame, timer, scoped keyboard and unload listeners,
private Blob download and 10 s URL release to projects.rs. This trades
34 lines of JS for more explicit Rust callback ownership and Web API
features. No eval substitute. Unchanged web/canvas.js 57, controls.js 72
(viewport/demo input), engine-worker.js 66, worker.js 19 (worker bootstrap
and transfer). Generated bindgen and Dioxus/form dependency glue including
the existing CSP evaluation requirement, CSS/build scripts and Playwright
are separate. See [measurements](measurements.md).

Keep [v1 semantics](../m4.5/recovery.md): compare exact body and token and
mutate projects/index during the same success callback, request strict
durability and acknowledge only on complete. No implicit migration. An old
client cannot validate a new generator even with identical storage.
