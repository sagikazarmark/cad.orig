//! Resolve the entire graph before reusing or building local geometry.
use super::*;
use anyhow::{Context, Result};
use cad_kit::{Assembly, Build, BuildCache, Part, Pose};

impl Component {
    pub fn buildable<T: Anchored + Build>() -> Self {
        Self {
            build: Some(build_part::<T>),
            ..Self::of::<T>()
        }
    }

    /// Evaluated geometry signatures omit presentation-only edits and
    /// stay within the kernel cache key budget.
    pub fn buildable_snapshot<T: Build>(
        anchors: fn(&Design) -> Anchors,
        signature: fn(&Design) -> Result<String>,
    ) -> Self {
        Self {
            signature: Some(signature),
            build: Some(build_part::<T>),
            ..Self::snapshot::<T>(anchors)
        }
    }
}

fn build_part<T: Build>(design: &Design) -> Result<Part> {
    let inputs = parameters::decode::<T>(&design.parameters)
        .map_err(|d| anyhow::anyhow!("{}: {}", d.path, d.message))?;
    let mut assembly = inputs.build()?;
    anyhow::ensure!(
        assembly.parts.len() == 1
            && assembly.instances.len() == 1
            && assembly.instances[0].part == 0
            && assembly.instances[0].pose == Pose::default(),
        "{} must supply one part at the origin",
        T::ID
    );
    Ok(assembly.parts.remove(0))
}

impl<R: BuildResolver> Build for Document<R> {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> = R::MANUFACTURING;
    fn build(&self) -> Result<Assembly> {
        self.build_cached(&mut BuildCache::default())
    }

    fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
        if let Some(issue) = self.validate().into_iter().find(|i| !i.warning) {
            anyhow::bail!("{}: {}", issue.path, issue.message);
        }
        v2::Document::from(self.clone()).build_cached(cache)
    }
}

impl<R: BuildResolver> Build for v2::Document<R> {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> = R::MANUFACTURING;
    fn build(&self) -> Result<Assembly> {
        self.build_cached(&mut BuildCache::default())
    }

    fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
        let worlds = self.resolve().map_err(|issues| {
            let issue = &issues[0];
            anyhow::anyhow!("{}: {}", issue.path, issue.message)
        })?;
        let mut assembly = Assembly::default();
        for def in &self.definitions {
            let recipe = lookup::<R>(&def.component).context("unsupported component")?;
            // A headless registration must also refuse a warm cache hit.
            let build = recipe.build.context("component has no kernel builder")?;
            // Manual frame edits affect placement only. The validated digest
            // identifies the exact imported bytes independently of that frame.
            let key = if def.component.model == reference::Reference::ID {
                serde_json::to_string(&("assembly/step/v1", &def.component.parameters["sha256"]))?
            } else if let Some(signature) = recipe.signature {
                format!(
                    "assembly/part/{}/{}",
                    def.component.model_version,
                    signature(&def.component)?
                )
            } else {
                serde_json::to_string(&("assembly/solid/v1", &def.component))?
            };
            let mut part = cache
                .part(key, || build(&def.component))
                .with_context(|| format!("building {}", def.id))?;
            part.id.clone_from(&def.id);
            part.name = format!("{} ({})", recipe.spec.name, def.id);
            part.reference = def.reference;
            if def.reference {
                part.color = [0.95, 0.61, 0.20];
            }
            assembly.add(part);
        }
        for (o, world) in self.instances.iter().zip(worlds) {
            let part = self
                .definitions
                .iter()
                .position(|d| d.id == o.definition)
                .context("missing definition")?;
            assembly.place(
                part,
                Pose {
                    translation: world.translation(),
                    // Keep the author's exact Euler representation for free poses.
                    rotation: if o.attachment.is_some() {
                        world.degrees()
                    } else {
                        o.rotation
                    },
                },
            );
        }
        Ok(assembly)
    }
}
