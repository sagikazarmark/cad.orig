//! Diagnostic builds of either UI. Count requested sizes, excluding allocator headers
//! and unused pages. System's realloc preserves the old block on failure.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use wasm_bindgen::prelude::*;

struct Meter;
#[global_allocator]
static METER: Meter = Meter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "profile-stacks")]
#[wasm_bindgen]
extern "C" {
    fn profile_change(old: usize, new: usize, bytes: usize);
}

// SAFETY: forward each request and its original pointer/layout to System.
// The counters never allocate or panic.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            #[cfg(feature = "profile-stacks")]
            profile_change(0, p as usize, layout.size());
            LIVE.fetch_add(layout.size(), Relaxed);
            COUNT.fetch_add(1, Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        #[cfg(feature = "profile-stacks")]
        profile_change(p as usize, 0, 0);
        LIVE.fetch_sub(layout.size(), Relaxed);
        COUNT.fetch_sub(1, Relaxed);
        unsafe { System.dealloc(p, layout) }
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let next = unsafe { System.realloc(p, layout, size) };
        if !next.is_null() {
            #[cfg(feature = "profile-stacks")]
            profile_change(p as usize, next as usize, size);
            LIVE.fetch_add(size.wrapping_sub(layout.size()), Relaxed);
        }
        next
    }
}

#[wasm_bindgen]
pub fn live_bytes() -> usize {
    LIVE.load(Relaxed)
}

#[wasm_bindgen]
pub fn live_count() -> usize {
    COUNT.load(Relaxed)
}
