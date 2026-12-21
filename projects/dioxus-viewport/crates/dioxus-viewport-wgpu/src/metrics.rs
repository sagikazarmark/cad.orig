//! Buffer payloads queued by this pipeline. Excludes GPU-side copies, textures
//! and implementation-specific allocation overhead.

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Writes {
    pub bytes: u64,
    pub uploads: u64,
    pub allocations: u64,
}

impl Writes {
    pub(crate) fn write(&mut self, bytes: u64, allocated: bool) {
        self.bytes += bytes;
        self.uploads += 1;
        self.allocations += u64::from(allocated);
    }

    fn add(&mut self, delta: Self) {
        self.bytes += delta.bytes;
        self.uploads += delta.uploads;
        self.allocations += delta.allocations;
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Counters {
    pub geometry: Writes,
    pub instances: Writes,
    pub uniforms: Writes,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

impl Counters {
    pub(crate) fn add(&mut self, delta: Self) {
        self.geometry.add(delta.geometry);
        self.instances.add(delta.instances);
        self.uniforms.add(delta.uniforms);
        self.hits += delta.hits;
        self.misses += delta.misses;
        self.evictions += delta.evictions;
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Metrics {
    pub uncached: bool,
    pub frame: Counters,
    pub total: Counters,
    pub entries: usize,
    pub resident_bytes: u64,
    pub inactive_bytes: u64,
    pub inactive_packet_bytes: u64,
}
