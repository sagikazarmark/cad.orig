### Problem

A single mounted `Checkbox` with an unchanged explicit binding retains allocations across repeated renders. This can add up in long-lived lists. The probe marks the child scope dirty directly, so the parent never has to build new props.

`use_checkbox_binding` in `src/components/checkbox/component.rs` unconditionally runs `let internal: Binding<CheckboxState> = use_signal(|| default_value).into();` before checking `binding` or `bool_binding`. Conversion creates scope-owned callbacks each time. This path is independent of `dioxus_field::use_binding`. Keeping the signal and wrapping its conversion in `use_hook` should allow reuse while preserving hook order. A native checkbox styled with daisyUI avoids the affected path.

### Standalone reproduction

Linux x86_64 (NixOS 26.11), rustc 1.100.1, release, native Dioxus VirtualDom, no platform renderer. Direct versions below; dioxus-field 0.9.0 is main `26e74aadadf89f92f06369b9c5f0b28126ce9f28`. The kit revision below is main.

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
kit={package="dioxus-daisyui-components",git="https://github.com/sagikazarmark/dioxus-daisyui-components",rev="c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615"}
```

Save `src/main.rs`:

```rust
use dioxus::prelude::*;
use dioxus_field::Binding;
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
fn checkbox() -> Element {
    use kit::components::checkbox::{Checkbox, CheckboxState};
    let s = use_signal(|| CheckboxState::Unchecked);
    let b = use_hook(|| Binding::from(s));
    rsx! { Checkbox { binding:b } }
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
    run(checkbox, ScopeId(4));
}
```

Run `cargo run --release`. Each line is the change in live requested Rust allocation bytes over another 1,000 renders, with mutation lists dropped. This measures live allocations while mounted, excluding unused allocator capacity. I expect roughly flat memory after warm-up with fixed inputs.

Observed twice in two fresh processes: `588412, 585536, 651072` bytes for the child (scope 4 in this minimal tree). Exact byte counts may vary by platform.
