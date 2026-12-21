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
314 lines. Studio's wasm-bindgen module store.js 135 → 100 (IDB open,
upgrade, list/load, compare/write/delete and errors). Moved Web Crypto IDs,
history, focus next frame, timer, scoped keyboard and unload listeners,
private Blob download and 10 s URL release to projects.rs. This trades
35 lines of JS for more explicit Rust callback ownership and Web API
features. No eval substitute. Unchanged web/canvas.js 57, controls.js 72
(viewport/demo input), engine-worker.js 66, worker.js 19 (worker bootstrap
and transfer). Generated bindgen and Dioxus/form dependency glue including
the existing CSP evaluation requirement, CSS/build scripts and Playwright
are separate. See [measurements](measurements.md).

Keep [v1 semantics](../m4.5/recovery.md): compare exact body and token and
mutate projects/index during the same success callback, request strict
durability and acknowledge only on complete. No implicit migration. An old
client cannot validate a new generator even with identical storage.

## Direct control and rollback

`just m5-storage` imports the exact `store.js` referenced in the
release's generated glue on a fresh loopback origin. In Chromium, all 15
read/write transactions reported `strict` and included both object stores.
Six resolved after completion. Seven conflicts (including matching
revision with wrong body, matching body with wrong revision and a stale
write after deletion) and two injected aborts rejected after abort.
The aborts occurred after queuing a replacement and a deletion. Both
preserved the previous and current bodies, revision, launcher and names.
An identical save did not rotate recovery. Deleting the non-current
project preserved the other launcher; deleting the last removed it.
This tests the browser transaction contract, including requested durability.
It cannot establish how the filesystem responds to power loss.

Use the [standalone repro](upstream/abort.md), add `js-sys="0.3"` and
append this control to its Rust source, then rebuild in that isolated
directory. Call `await m.direct(()=>new Promise(r=>setTimeout(r,40)))` in
the same console. The tested result is `true`. A request on the original
read transaction after the timer fails. No live Studio database is involved.

```rust
#[wasm_bindgen]
pub async fn direct(timer: js_sys::Function) -> bool {
    let db = DatabaseBuilder::new("direct").version(1)
        .add_object_store(ObjectStoreBuilder::new("items"))
        .build().await.unwrap();
    let tx=db.transaction(&["items"],idb::TransactionMode::ReadWrite).unwrap();
    let store=tx.object_store("items").unwrap();
    let k=JsValue::from_str("sample");
    assert!(store.get(k.clone()).unwrap().await.unwrap().is_none());
    store.put(&k,Some(&k)).unwrap().await.unwrap();
    tx.abort().unwrap().await.unwrap();
    let tx=db.transaction(&["items"],idb::TransactionMode::ReadOnly).unwrap();
    let store=tx.object_store("items").unwrap();
    assert!(store.get(k.clone()).unwrap().await.unwrap().is_none());
    let wait=timer.call0(&JsValue::NULL).unwrap();
    wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&wait)).await.unwrap();
    store.get(k).is_err()
}
```

`just m5-rollback` creates a rack project on M4.5 in a disposable Chromium
profile. M5 reopens it, wins a two-version write race, then M4.5 reopens
and edits the winner. M5 reads that edit after a restart. Parsed backups
match at each transfer. A second control adds a Gridfinity document,
switches back to the rack and restarts M4.5. It refuses the unknown
inactive model, opens no document and leaves the entire IDB record
(including previous body and revision) unchanged. M5 then recovers the
mixed project. Keep the exact project format and body comparison
even when the revision matches. Recovery and deletion tests remain in
`projects45.mjs`. Back up first and use a separate profile when testing a
downgrade. Reconsider Rust IDB only after one implementation demonstrates
strict mode, explicit keys, synchronous conditional requests, completion
and abort across all stores, and passes those same failure tests. A
successful request or an elapsed debounce interval cannot signal a save.
