use super::*;
use cad_documents::solid_inputs::package::{MAX_BYTES, Template};

#[derive(Subcommand)]
pub(super) enum Action {
    /// List public fields, limits, defaults and presets.
    Describe { file: PathBuf },
    /// Check the default, every preset and the opening configuration with OCCT.
    Validate { file: PathBuf },
    /// Build a variant and write it next to the native config and geometry.
    Generate {
        file: PathBuf,
        #[arg(long)]
        preset: Option<String>,
        /// JSON object of public fields to change after applying the preset.
        #[arg(long)]
        overrides: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_delimiter=',',default_value="step",value_parser=["step","stl","glb","3mf","zip"])]
        format: Vec<String>,
    },
}

pub(super) fn run(action: Action, json: bool) -> Checked<()> {
    let file = match &action {
        Action::Describe { file } | Action::Validate { file } | Action::Generate { file, .. } => {
            file
        }
    };
    let read = |file: &Path| project::bytes(file, MAX_BYTES).map_err(|e| error("template.read", e));
    let package = Template::read(&read(file)?).map_err(|d| vec![d])?;
    let inputs = package.inputs();
    let d = inputs.descriptor();
    let build = |values: &Value, quality| {
        let proposal = inputs.evaluate(values, None).map_err(|d| vec![d])?;
        let start = Instant::now();
        cad_documents::generate(&proposal.design, 1, quality, || {
            start.elapsed().as_secs_f64() * 1000.
        })
        .map_err(|issues| {
            issues
                .into_iter()
                .map(|issue| inputs.project(issue, values, None))
                .collect::<Vec<_>>()
        })
    };
    match action {
        Action::Describe { .. } => println!(
            "{:#}",
            json!({"descriptor":d,"initial":package.initial(),"notice":package.notice()})
        ),
        Action::Validate { .. } => {
            build(&d.defaults, Quality::Preview)?;
            for preset in &d.presets {
                build(&preset.values, Quality::Preview)?;
            }
            build(package.initial(), Quality::Preview)?;
            if json {
                println!(
                    "{}",
                    json!({"valid":true,"identity":d.identity,"presets":d.presets.len()})
                );
            } else {
                println!("Valid: {} ({} presets)", d.name, d.presets.len());
            }
        }
        Action::Generate {
            preset,
            overrides,
            out,
            format,
            ..
        } => {
            let mut values = match preset {
                None => package.initial().clone(),
                Some(name) => d
                    .presets
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or_else(|| error("template.preset", "Unknown preset"))?
                    .values
                    .clone(),
            };
            if let Some(path) = overrides {
                let raw = read(&path)?;
                cad_input::preflight(&raw, MAX_BYTES).map_err(|d| vec![d])?;
                let changes: serde_json::Map<String, Value> = serde_json::from_slice(&raw)
                    .map_err(|e| error("template.overrides", e.to_string()))?;
                for (field, v) in changes {
                    values[field] = v;
                }
            }
            let job = build(&values, Quality::Manufacturing)?;
            let bytes = package.variant(&values).map_err(|d| vec![d])?;
            let out = output_dir(&out).map_err(|e| error("output_dir", format!("{e:#}")))?;
            let manifest = export(&job, &out, &format, cad_kit::ExportMark::None)
                .map_err(|e| error("export", format!("{e:#}")))?;
            fs::File::create_new(out.join("variant.cad-template.json"))
                .and_then(|mut f| f.write_all(&bytes))
                .map_err(|e| error("template.write", e.to_string()))?;
            if json {
                println!("{manifest}");
            } else {
                println!("Wrote {}", out.display());
            }
        }
    }
    Ok(())
}
