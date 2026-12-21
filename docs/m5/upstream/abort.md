## Description

`Transaction::write(...).collection(...).put(...)` persists the write even
when the enclosing transaction is explicitly aborted. The transaction type
documents atomic operations across collections. This happens with just one.

## Reproduction Steps

Use an empty directory, the wasm32-unknown-unknown target and a fresh browser
profile. `Cargo.toml`:

```toml
[workspace]
[package]
name="rollback"
edition="2024"
version="0.1.0"
[lib]
crate-type=["cdylib"]
[dependencies]
dioxus-indexeddb="=0.0.3"
idb="=0.6.5"
wasm-bindgen="=0.2.130"
wasm-bindgen-futures="=0.4.80"
```

`src/lib.rs`:

```rust
use dioxus_indexeddb::Transaction;
use idb::builder::{DatabaseBuilder, ObjectStoreBuilder};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub async fn check() -> bool {
    let db = DatabaseBuilder::new("abort-test").version(1)
        .add_object_store(ObjectStoreBuilder::new("items").auto_increment(true))
        .build().await.unwrap();
    let db = Rc::new(RefCell::new(db));
    let tx = Transaction::write(db.clone(), vec!["items".into()]);
    tx.collection::<String>("items").unwrap().put("a", &"sample".into()).await.unwrap();
    tx.abort().unwrap();
    let read = Transaction::read(db, vec!["items".into()]);
    read.collection::<String>("items").unwrap().get_all().await.unwrap().is_empty()
}
```

```sh
cargo build --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir web target/wasm32-unknown-unknown/release/rollback.wasm
python3 -m http.server 8000 --bind 127.0.0.1 --directory web
```

Open http://127.0.0.1:8000/ and run in the console:

```js
const m = await import("/rollback.js"); await m.default(); await m.check()
```

## Expected Behavior

`true`: after successful abort, the empty store is still empty.

## Actual Behavior

`false` in two independent clean browser contexts. Both `put` and `abort`
return success, then the new read sees data.

## Environment

Linux x86-64, Rust 1.100.1, dioxus-indexeddb 0.0.3, Dioxus 0.6.3,
idb 0.6.5, wasm-bindgen CLI 0.2.130, Chromium 157.0.8103.78.

## Additional Context

In `src/transaction.rs`, `collection` passes the database to the collection,
and `abort` returns Ok without calling an IDB transaction. `Collection::put`
creates and commits its own transaction in `src/collection.rs`. Workaround:
use a single native IDBTransaction and its object stores directly and wait
for completion or abort.
