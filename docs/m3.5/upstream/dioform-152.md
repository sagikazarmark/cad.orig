### Problem

The `context: form.text(fields.display_name())` pattern in `demo/src/examples/dioxus_field_registry.rs` invokes `From<TextBinding> for FieldContext` on each render. A mounted component using that conversion retains about 1.5 MB per 1,000 renders here, even with no edits and no child components. This affects long-lived forms that redraw frequently.

The field convention conversion in `crates/dioform/src/lib.rs` calls `convention_binding`, which creates a fresh `ReadSignal` and callbacks with scope lifetimes. This happens before any control gets the context; neither a control nor `dioxus_field::use_binding` is needed to reproduce it. Could Dioform offer a stable hook for this use case and update the example? For a fixed field on a fixed form I can work around this by keeping the converted binding in `use_hook` and updating the metadata separately, as in the second case below.

### Standalone reproduction

Linux x86_64, NixOS 26.11, rustc 1.100.1, native release VirtualDom without a renderer. Dioform 0.11.0 (`ceb1f2390536bc5dcb4b26b04f48a4c469cebfbc`); main `6cd1a7dde97c735bb0d6a567db782138cacb657a` has the same library sources.

In an empty directory save `Cargo.toml`:

```toml
[workspace]
[package]
name="binding-probe"
version="0.1.0"
edition="2024"
[dependencies]
dioxus={version="=0.7.10",default-features=false,features=["minimal"]}
dioxus-field="=0.9.0"
dioform={version="=0.11.0",features=["dioxus-field"]}
```

Save `src/main.rs`:

```rust
use dioxus::prelude::*;
use dioxus_field::{Binding, FieldContext};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static BYTES: AtomicUsize = AtomicUsize::new(0);
struct Meter;
#[global_allocator]
static M: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            BYTES.fetch_add(l.size(), Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        BYTES.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

use dioform::{Form, use_form};
#[derive(Clone, PartialEq, Form)]
struct Profile {
    name: String,
}
fn fallback() -> Element {
    let form = use_form(Profile {
        name: String::new(),
    });
    let field = form.text(Profile::fields().name());
    std::hint::black_box(FieldContext::from(field));
    rsx! { "field" }
}
fn explicit() -> Element {
    let form = use_form(Profile {
        name: String::new(),
    });
    let field = form.text(Profile::fields().name());
    let meta = field.meta();
    let b = use_hook(|| Binding::<String>::from(field));
    std::hint::black_box(FieldContext::new(b).with_meta(meta));
    rsx! { "field" }
}
fn run(app: fn() -> Element, id: ScopeId) {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..3 {
        let before = BYTES.load(Relaxed);
        for _ in 0..1000 {
            dom.mark_dirty(id);
            drop(dom.render_immediate_to_vec());
        }
        println!("{}", BYTES.load(Relaxed) as isize - before as isize);
    }
}
fn main() {
    run(fallback, ScopeId::APP);
    run(explicit, ScopeId::APP);
}
```

Run `cargo run --release`. Each line is the change in live requested Rust allocation bytes over another 1,000 renders, with mutation lists dropped. I expected roughly flat usage after warm-up for both cases. In two fresh runs I got `1651136, 1651072, 1520000` for direct conversion, then `824, 0, 0` for the stable control. Exact byte counts may vary by platform.
