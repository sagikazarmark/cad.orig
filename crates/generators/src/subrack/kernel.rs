use super::*;
use cad_kit::{Assembly, Build, BuildCache};

impl Build for Subrack {
    fn build(&self) -> anyhow::Result<Assembly> {
        self.build_cached(&mut BuildCache::default())
    }
    fn build_cached(&self, cache: &mut BuildCache) -> anyhow::Result<Assembly> {
        self.layout()
            .map_err(|issues| anyhow::anyhow!("{issues:?}"))?
            .document
            .build_cached(cache)
    }
}

impl Build for Shape {
    fn build(&self) -> anyhow::Result<Assembly> {
        anyhow::bail!("Layout checkpoint: no subrack solids yet")
    }
}
