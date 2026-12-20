# Model API

The kernel-free `parameters` crate exposes the following contract (signatures
abbreviated). Implement `Parameters` on the parameter struct itself. Use
`#[serde(deny_unknown_fields)]` on each object. Schemars derives inline
schemas, including doc comments, `#[schemars(range(min=..., max=...))]`
and optional `extend("x-unit"="mm", "x-step"=0.1, "x-slider"=true,
"x-advanced"=true, "x-visible-if"={"ventilation":true})` hints. Conditional
keys refer to siblings. Use JSON pointers relative to the parameter object.

```rust
pub trait Parameters: Default + Serialize + DeserializeOwned + JsonSchema {
    const ID: &'static str;
    const NAME: &'static str;
    const DESCRIPTION: &'static str;
    const VERSION: u32 = 1;
    fn validate(&self) -> Vec<Diagnostic> { vec![] }
    fn presets() -> Vec<(&'static str, Self)> { vec![] }
}
// Diagnostic::error(path: &str, code: &str, message: impl Into<String>)
// Diagnostic::warning(...) with the same arguments
// public fields path,code,message:String, warning:bool
pub struct Design {
    pub format_version: u32, pub model: String, pub model_version: u32,
    pub parameters: serde_json::Value,
}
// Spec::of::<T>(); Clone, Serialize
// fields id,name,description: &'static str, version:u32, schema:Value,
// defaults:Design, presets:Vec<(String,Design)>
// spec.validate(&Design) -> Vec<Diagnostic>
```

In the `generators` crate, implement `cad_kit::Build` under
`#[cfg(feature="kernel")]`. Public functions `generators::catalog() -> Vec<Spec>`,
`generators::validate(&Design) -> Vec<Diagnostic>` and (kernel feature)
`generators::generate(design: &Design, revision: u32, quality: cad_kit::Quality,
now: impl Fn() -> f64) -> Result<cad_kit::Job, Vec<Diagnostic>>` cover
discovery and dispatch.

```rust
pub trait Build: Parameters {
    const PREVIEW: Quality = Quality::Preview;
    fn build(&self) -> anyhow::Result<Assembly>;
}
// cad_kit::{Assembly,Part,Pose,Quality,Job}, cadrum::Solid
// Assembly::default(); assembly.add(part:Part) -> usize
// assembly.place(index:usize, pose:Pose); assembly.single(part:Part) [associated fn]
// Part::new(id:&str,name:&str,solid:Solid,color:[f32;3]) -> Part
// part.print(pose:Pose) -> Part; part.reference() -> Part
// Pose::default() = identity, Pose::at(x:f64,y:f64,z:f64)
// Pose { translation:[f64;3], rotation:[f64;3] } // XYZ degrees then translate
// pub struct Assembly {pub parts:Vec<Part>,pub instances:Vec<Instance>}
// pub struct Instance {pub part:usize,pub pose:Pose}
// pub struct Part {pub id:String,pub name:String,pub solid:Solid,pub color:[f32;3],
//                  pub print:Pose,pub reference:bool}
// Quality::{Interactive,Preview,Manufacturing}
// Job {pub design:Design, pub assembly:Assembly, pub manifest:Value, pub scene:preview::Scene}
// job.export(&self, ext:&str, part:Option<&str>) -> anyhow::Result<Vec<u8>>
// ext = step/stl/glb/3mf/zip/manifest/json. None = entire design.
```

`job.manifest` contains `configuration`, `timings_ms`, `diagnostics`,
`parts` (id, name, reference, bounds, volume_mm3, print), `instances`
(part index and pose, array index equals preview instance ID). Preview
part IDs are definition indices. Use stable lowercase ASCII slugs for IDs.
`Build::build` expects validated values. Submit untrusted documents through
`generators::generate` or `Job::generate::<T>` to enforce schema and model
rules. The recipe's `PREVIEW` constant resolves requests for Preview; the
legacy gauge elects Manufacturing. Explicit Interactive and Manufacturing
requests keep their requested settings.
