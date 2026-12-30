//! Bind the retained job to its registered source. Neither plan JSON nor
//! editable labels supply manufacturing permissions.
use anyhow::{Context, Result, ensure};
use cad_kit::{
    Assembly, Build, BuildCache, Definition, Job, Manufacturing, ManufacturingPolicy, Quality,
};
use cad_prepare::{Plan, kernel::Material};
use parameters::{Design, Diagnostic, Parameters};

// Only a layout registered with its expansion can authorize a measured job.
// Use plain comments: Schemars includes doc comments in the family schema.
#[derive(Default, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub(super) struct Layout<T>(T);

impl<T: Parameters> Parameters for Layout<T> {
    const ID: &'static str = T::ID;
    const VERSION: u32 = T::VERSION;
    const NAME: &'static str = T::NAME;
    const DESCRIPTION: &'static str = T::DESCRIPTION;
    fn validate(&self) -> Vec<Diagnostic> {
        self.0.validate()
    }
    fn validate_source(&self, source: &serde_json::Value) -> Vec<Diagnostic> {
        self.0.validate_source(source)
    }
    fn presets() -> Vec<(&'static str, Self)> {
        T::presets()
            .into_iter()
            .map(|(name, value)| (name, Self(value)))
            .collect()
    }
}

impl<T: Build> Build for Layout<T> {
    const MANUFACTURING: Option<ManufacturingPolicy> = Some(assembly_policy);
    const PREVIEW: Quality = T::PREVIEW;
    fn build(&self) -> Result<Assembly> {
        self.0.build()
    }
    fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
        self.0.build_cached(cache)
    }
    fn prototype_parts(&self) -> Option<&'static [&'static str]> {
        self.0.prototype_parts()
    }
}

#[test]
fn layout_registration_preserves_the_family_contract_and_binds_policy() {
    fn check<T: Build>() {
        let family = parameters::Spec::of::<T>();
        let registered = parameters::Spec::of::<Layout<T>>();
        assert_eq!(family, registered);
        let mut bad = family.defaults.clone();
        bad.parameters["unknown"] = true.into();
        assert!(!family.validate(&bad).is_empty());
        assert_eq!(family.validate(&bad), registered.validate(&bad));
        let raw = Job::generate::<T>(&family.defaults, 1, Quality::Preview, || 0.).unwrap();
        assert!(raw.manufacturing().is_err());
        assert!(Material::measure(&raw).is_err());
        let composed = crate::generate(&family.defaults, 1, Quality::Preview, || 0.).unwrap();
        assert!(Material::measure(&composed).is_ok());
    }
    check::<generators::gridfinity::Layout>();
    check::<generators::subrack::Subrack>();
}

/// Private worker requests ride the existing ticketed binary transfer.
pub fn transfer(job: &Job, ext: &str, payload: Option<&str>) -> Result<Vec<u8>> {
    match ext {
        "interference" => {
            ensure!(job.design.model == "assembly", "Select an assembly");
            Ok(serde_json::to_vec(&job.interference().pairs)?)
        }
        "stock" => Ok(serde_json::to_vec(Material::measure(job)?.stock())?),
        "zip" if payload.is_some_and(|s| s.starts_with('-')) => {
            job.export_marked(ext, None, cad_kit::ExportMark::parse(payload.unwrap())?)
        }
        "plate" | "plates" => {
            let payload = payload.context("Missing plan")?;
            // Unmarked requests retain the original tuple encoding.
            let (mark, body) = payload
                .split_once('\n')
                .filter(|(s, _)| s.starts_with('-'))
                .unwrap_or(("", payload));
            let (plan, plate): (Plan, Option<u32>) = serde_json::from_str(body)?;
            ensure!(
                (ext == "plate") == plate.is_some(),
                "Specify one plate or all"
            );
            Material::measure(job)?.export_marked(
                job,
                &plan,
                plate,
                cad_kit::ExportMark::parse(mark)?,
            )
        }
        _ => job.export(ext, payload),
    }
}

pub(crate) fn assembly_policy(job: &Job) -> Result<Manufacturing> {
    let a = &job.assembly;
    let source = &job.design;
    let layout = if crate::supports_materialize(&source.model) {
        Some(crate::materialize(source).map_err(|_| anyhow::anyhow!("Invalid layout"))?)
    } else {
        ensure!(
            !crate::validate(source).iter().any(|d| !d.warning),
            "Invalid design"
        );
        None
    };
    let approved_group = layout.as_ref().and_then(|l| l.prototype);
    let expanded = layout.as_ref().map(|l| Design::new(&l.document));
    let design = expanded.as_ref().unwrap_or(source);
    // Keep original JSON numbers for assembly recipes: re-encoding a typed
    // component here can change the persisted geometry key.
    let defs = design.parameters["definitions"]
        .as_array()
        .context("Missing definitions")?;
    let instances = design.parameters["instances"]
        .as_array()
        .context("Missing instances")?;
    ensure!(
        design.model == "assembly"
            && defs.len() == a.parts.len()
            && instances.len() == a.instances.len(),
        "Incomplete assembly"
    );
    let mut definitions = Vec::with_capacity(a.parts.len());
    for (d, part) in defs.iter().zip(&a.parts) {
        ensure!(
            d["id"] == part.id && d["reference"] == part.reference,
            "Inconsistent definition"
        );
        let definition = if part.reference {
            Definition::Reference
        } else {
            let recipe = &d["component"];
            let model = recipe["model"]
                .as_str()
                .context("Missing component recipe")?;
            let restricted = approved_group.is_none()
                && (source.model == "modular-subrack" || model == "subrack-part");
            Definition::Component {
                recipe: recipe.clone(),
                restricted,
            }
        };
        definitions.push(definition);
    }
    let mut occurrences = Vec::with_capacity(a.instances.len());
    for (row, instance) in instances.iter().zip(&a.instances) {
        let part = a.parts.get(instance.part).context("Missing part")?;
        let id = row["id"].as_str().context("Missing occurrence")?;
        ensure!(row["definition"] == part.id, "Inconsistent occurrence");
        occurrences.push(Some(id.to_owned()));
    }
    Ok(Manufacturing {
        definitions,
        occurrences,
        approved_group,
    })
}
