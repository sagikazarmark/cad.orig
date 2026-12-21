### Problem

`use_binding(None, false)` with no field context retains live allocations on every render of the same mounted scope. A control that creates one explicit binding in `use_hook` plateaus. This affects long-lived standalone inputs even when the value never changes.

In `src/lib.rs`, the fallback calls `internal.into()` each time. `From<Signal<T>>` constructs a `ReadSignal` and write and commit callbacks; `new_with_identity` also constructs a focus-exit callback. These handles use the enclosing scope's lifetime. Could the fallback binding itself be initialized once per mount, keeping hook order unconditional and explicit/context precedence intact? Passing a stable explicit binding is a consumer workaround.

### Standalone reproduction

Linux x86_64 (NixOS 26.11), rustc 1.100.1, release, native Dioxus VirtualDom, no platform renderer. Direct versions below; dioxus-field 0.9.0 is main `26e74aadadf89f92f06369b9c5f0b28126ce9f28`.

In an empty directory, save `Cargo.toml`:

```toml
[workspace]
[package]
name="binding-probe"
version="0.1.0"
edition="2024"
[dependencies]
dioxus={version="=0.7.10",default-features=false,features=["minimal"]}
dioxus-field="=0.9.0"
```

Save `src/main.rs`:

```rust
use dioxus::prelude::*;
use dioxus_field::{Binding, use_binding};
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
fn fallback() -> Element {
    std::hint::black_box(use_binding(None, false));
    rsx! { "field" }
}
fn explicit() -> Element {
    let s = use_signal(|| false);
    let b = use_hook(|| Binding::from(s));
    std::hint::black_box(use_binding(Some(b), false));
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

Run `cargo run --release`. Each line is the change in live requested Rust allocation bytes over another 1,000 renders, with mutation lists dropped. This measures live allocations while mounted, excluding unused allocator capacity. I expect roughly flat memory after warm-up with fixed inputs.

Observed twice in two fresh processes: `585600, 585536, 651072` for fallback, then `192, 0, 0` for the explicit control. Exact byte counts may vary by platform.
