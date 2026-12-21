//! Inserted only in the M2 archive. Keep allocations outside hot spans.
use std::{cell::RefCell, collections::BTreeMap, time::Instant};

thread_local! {
    static EVENTS: RefCell<Vec<(&'static str, u64)>> = RefCell::new(Vec::with_capacity(128));
}

pub fn reset() {
    EVENTS.with_borrow_mut(Vec::clear);
}

pub fn record(name: &'static str, start: Instant) {
    let ns = start.elapsed().as_nanos() as u64;
    EVENTS.with_borrow_mut(|events| events.push((name, ns)));
}

pub fn events() -> BTreeMap<&'static str, Vec<u64>> {
    EVENTS.with_borrow(|events| {
        let mut map = BTreeMap::new();
        for &(name, ns) in events {
            map.entry(name).or_insert_with(Vec::new).push(ns);
        }
        map
    })
}

#[macro_export]
macro_rules! timed {
    ($name:literal, $expr:expr) => {{
        let start = std::time::Instant::now();
        let result = $expr;
        $crate::probe::record($name, start);
        result
    }};
}
