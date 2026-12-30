use anyhow::{Context, Result, ensure};
use cad_documents::fit::{self, Fit};
use cad_input::DESIGN_BYTES;
use cad_kit::{ExportMark, Job, Quality, interference::Finding};
use cadrum::Solid;
use clap::{Args, Parser, Subcommand};
use parameters::{Design, Diagnostic, Spec};
use serde_json::{Value, json};
#[path = "cad/prepare.rs"]
mod prepare;
#[path = "cad/project.rs"]
mod project;
#[path = "cad/snapshot.rs"]
mod snapshot;
#[path = "cad/solid.rs"]
mod solid;
#[path = "cad/template.rs"]
mod template;
use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

#[derive(Parser)]
#[command(about = "Discover, validate and build parametric CAD designs", version)]
struct Cli {
    /// Print machine-readable results.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Inspect, check or build a self-contained native template.
    #[command(subcommand)]
    Template(template::Action),
    /// Private assembly v2 component snapshots and construction frames.
    #[command(subcommand)]
    Snapshot(snapshot::Action),
    /// Edit or explain a solid-part Design.
    #[command(subcommand)]
    Solid(solid::Action),
    /// Arrange, inspect, validate and export the active document's manufacturing plan.
    #[command(subcommand)]
    Prepare(prepare::Action),
    /// Manage private .cadproject.json backups; outputs may include original STEP headers.
    #[command(subcommand)]
    Project(project::Action),
    /// List registered models.
    #[command(alias = "models")]
    List,
    /// Show a model's identity, defaults and presets. JSON includes its schema.
    Describe(Model),
    /// Print a model's parameter schema as JSON.
    Schema(Model),
    /// Print named preset configurations as JSON.
    Presets(Model),
    /// Print a complete design as JSON.
    Defaults {
        #[command(flatten)]
        model: Model,
        #[arg(long)]
        preset: Option<String>,
    },
    /// Check a design document without generating geometry.
    Validate {
        #[arg(required_unless_present = "config", conflicts_with = "config")]
        file: Option<PathBuf>,
        #[arg(long)]
        config: Option<PathBuf>,
    },
    /// Build a design from a config file or a model's defaults.
    Generate {
        #[arg(required_unless_present_any=["model","config"], conflicts_with_all=["model","config"])]
        file: Option<PathBuf>,
        #[arg(long, conflicts_with = "model")]
        config: Option<PathBuf>,
        #[arg(long)]
        model: Option<String>,
        /// A new or empty directory.
        #[arg(long)]
        out: PathBuf,
        /// Geometry formats and/or bundle. Config and manifest are always written.
        #[arg(long, value_delimiter = ',', default_value = "step,stl,glb,3mf,zip",
              value_parser = ["step", "stl", "glb", "3mf", "zip"])]
        format: Vec<String>,
        /// Mark raw prototype files despite known assembly overlaps.
        #[arg(long)]
        accept_fit_conflict: bool,
        /// Mark raw prototype files when assembly checks are inconclusive.
        #[arg(long)]
        accept_unchecked_fit: bool,
    },
    /// Measure the solids in a STEP file.
    Inspect { path: PathBuf },
    /// Print an independent editable v2 assembly from a layout.
    Materialize { file: PathBuf },
    /// Report quantities without building solids.
    Quantities { file: PathBuf },
    /// Check all placed pairs, including references, for contact or overlap.
    Interference { file: PathBuf },
}

#[derive(Args)]
#[group(required = true, multiple = false)]
struct Model {
    id: Option<String>,
    #[arg(long)]
    model: Option<String>,
}

impl Model {
    fn spec(self) -> Checked<Spec> {
        find(&self.id.or(self.model).expect("clap requires a model"))
    }
}

type Checked<T> = Result<T, Vec<Diagnostic>>;

fn error(code: &str, message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error("", code, message)]
}

fn find(id: &str) -> Checked<Spec> {
    cad_documents::catalog()
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| error("unknown_model", format!("Unknown model: {id}")))
}

fn load(path: &Path) -> Checked<Design> {
    let bytes = project::bytes(path, DESIGN_BYTES).map_err(|e| error("read_config", e))?;
    cad_input::preflight(&bytes, DESIGN_BYTES).map_err(|d| vec![d])?;
    serde_json::from_slice::<Design>(&bytes)
        .map_err(|e| error("invalid_json", format!("{}: {e}", path.display())))
}

fn validate(design: &Design) -> Checked<Vec<Diagnostic>> {
    let diagnostics = cad_documents::validate(design);
    if diagnostics.iter().any(|d| !d.warning) {
        Err(diagnostics)
    } else {
        Ok(diagnostics)
    }
}

fn print_diagnostics(diagnostics: &[Diagnostic]) {
    for d in diagnostics {
        let level = if d.warning { "warning" } else { "error" };
        eprintln!("{level} [{}] {}: {}", d.code, d.path, d.message);
    }
}

fn prototype_mark(fit: &Fit, conflict: bool, unchecked: bool) -> Result<ExportMark, String> {
    match fit {
        Fit::Conflict(reason) if !conflict => Err(format!(
            "{reason} Use --accept-fit-conflict only for a test prototype."
        )),
        Fit::Unchecked(reason) if !unchecked => Err(format!(
            "{reason} Use --accept-unchecked-fit only for a test prototype."
        )),
        Fit::Conflict(_) => Ok(ExportMark::Override),
        Fit::Unchecked(_) => Ok(ExportMark::Unchecked),
        _ => Ok(ExportMark::None),
    }
}

fn run(cli: Cli) -> Checked<()> {
    match cli.command {
        Command::Template(action) => template::run(action, cli.json)?,
        Command::Solid(action) => solid::run(action)?,
        Command::Snapshot(action) => snapshot::run(action)?,
        Command::Prepare(action) => prepare::run(action, cli.json)?,
        Command::Project(action) => project::run(action, cli.json)?,
        Command::List => {
            let catalog = cad_documents::catalog();
            if cli.json {
                let models: Vec<_> = catalog.iter().map(|s| json!({
                    "id":s.id, "version":s.version, "name":s.name, "description":s.description,
                    "family":cad_documents::family(s.id),"materialize":cad_documents::supports_materialize(s.id),
                    "quantities":cad_documents::supports_materialize(s.id)
                })).collect();
                println!("{}", json!(models));
            } else {
                for s in catalog {
                    println!("{}\tv{}\t{}\t{}", s.id, s.version, s.name, s.description);
                }
            }
        }
        Command::Describe(model) => {
            let spec = model.spec()?;
            if cli.json {
                println!("{}", json!(spec));
            } else {
                println!(
                    "{} · {} v{}\n{}\n\nDefaults:\n{:#}",
                    spec.name,
                    spec.id,
                    spec.version,
                    spec.description,
                    json!(spec.defaults)
                );
                for (name, _) in spec.presets {
                    println!("Preset: {name}");
                }
            }
        }
        Command::Schema(model) => println!("{:#}", model.spec()?.schema),
        Command::Presets(model) => println!("{:#}", json!(model.spec()?.presets)),
        Command::Defaults { model, preset } => {
            let spec = model.spec()?;
            let design = match preset {
                None => spec.defaults,
                Some(name) => {
                    spec.presets
                        .into_iter()
                        .find(|(n, _)| *n == name)
                        .ok_or_else(|| error("unknown_preset", format!("Unknown preset: {name}")))?
                        .1
                }
            };
            println!("{:#}", json!(design));
        }
        Command::Validate { file, config } => {
            let path = file.or(config).expect("clap requires a design");
            let diagnostics = validate(&load(&path)?)?;
            if cli.json {
                println!("{}", json!({"valid":true,"diagnostics":diagnostics}));
            } else {
                print_diagnostics(&diagnostics);
                println!("Valid: {}", path.display());
            }
        }
        Command::Generate {
            file,
            config,
            model,
            out,
            format,
            accept_fit_conflict,
            accept_unchecked_fit,
        } => {
            let design = match file.or(config) {
                Some(path) => load(&path)?,
                None => find(&model.expect("clap requires a model or config"))?.defaults,
            };
            let diagnostics = validate(&design)?;
            if !cli.json {
                print_diagnostics(&diagnostics);
            }
            let start = Instant::now();
            let mut job = cad_documents::generate(&design, 1, Quality::Manufacturing, || {
                start.elapsed().as_secs_f64() * 1000.
            })?;
            let fit = if design.model == "assembly" {
                fit::assembly(&design, &json!(job.interference().pairs))
            } else {
                Fit::NotRequested
            };
            let mark = if format.iter().any(|f| f != "glb") {
                prototype_mark(&fit, accept_fit_conflict, accept_unchecked_fit)
                    .map_err(|e| error("fit", e))?
            } else {
                ExportMark::None
            };
            job.manifest["fit"] = json!(fit);
            let out = output_dir(&out).map_err(|e| error("output_dir", format!("{e:#}")))?;
            let manifest =
                export(&job, &out, &format, mark).map_err(|e| error("export", format!("{e:#}")))?;
            if cli.json {
                println!("{manifest}");
            } else {
                if let Some(reason) = fit.warning() {
                    eprintln!("{reason}");
                }
                let info: Value = serde_json::from_str(&manifest).expect("generated manifest");
                let layout = &info["export"];
                if layout["layout"] == "unarranged_row" {
                    eprintln!(
                        "Unarranged print row: {} mm (XYZ). Use cad prepare arrange to check bed placement.",
                        layout["print_size_mm"]
                    );
                }
                println!("Wrote raw geometry to {}", out.display());
            }
        }
        Command::Materialize { file } => {
            let layout = cad_documents::materialize(&load(&file)?)?;
            println!("{:#}", json!(Design::new(&layout.document)));
        }
        Command::Quantities { file } => {
            let layout = cad_documents::materialize(&load(&file)?)?;
            if cli.json {
                println!("{}", layout.report)
            } else {
                println!("{}", layout.text)
            }
        }
        Command::Inspect { path } => {
            let info = fs::File::open(&path)
                .map_err(anyhow::Error::from)
                .and_then(inspect)
                .map_err(|e| error("inspect", format!("{}: {e:#}", path.display())))?;
            if cli.json {
                println!("{info}");
            } else {
                println!(
                    "{} solids, {} faces, dimensions {} mm, volume {} mm³",
                    info["solids"], info["faces"], info["dimensions"], info["volume_mm3"]
                );
            }
        }
        Command::Interference { file } => {
            let design = load(&file)?;
            let diagnostics = validate(&design)?;
            let start = Instant::now();
            let job = cad_documents::generate(&design, 1, Quality::Preview, || {
                start.elapsed().as_secs_f64() * 1000.
            })?;
            let report = job.interference();
            if cli.json {
                println!("{}", json!(report));
            } else {
                print_diagnostics(&diagnostics);
                println!(
                    "{} pairs, {} kernel candidates",
                    report.pairs.len(),
                    report.candidates
                );
                for pair in report.pairs {
                    let [a, b] = pair.instances.map(|i| {
                        let item = &report.instances[i];
                        let label = item.id.unwrap_or(item.part);
                        let suffix = if item.reference { " (reference)" } else { "" };
                        format!("{i}:{label}{suffix}")
                    });
                    print!("{a} / {b}: ");
                    match pair.finding {
                        Finding::Contact => println!("contact"),
                        Finding::Separation => println!("separation"),
                        Finding::Overlap { volume_mm3 } => println!("overlap, {volume_mm3} mm³"),
                        Finding::Unknown { reason } => println!("unknown: {reason}"),
                    }
                }
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(diagnostics) => {
            if json {
                eprintln!("{}", json!({"valid":false,"diagnostics":diagnostics}));
            } else {
                print_diagnostics(&diagnostics);
            }
            ExitCode::FAILURE
        }
    }
}

fn output_dir(out: &Path) -> Result<PathBuf> {
    let dir = std::path::absolute(out)?;
    let mut prefix = PathBuf::new();
    for component in dir.components() {
        ensure!(
            component != Component::ParentDir && component.as_os_str() != "fixtures",
            "refusing unsafe output directory {}",
            dir.display()
        );
        prefix.push(component);
        ensure!(
            !prefix.is_symlink(),
            "refusing symlink {}",
            prefix.display()
        );
    }
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    ensure!(
        fs::read_dir(&dir)?.next().is_none(),
        "output directory must be empty: {}",
        dir.display()
    );
    Ok(dir)
}

fn export(job: &Job, out: &Path, formats: &[String], mark: ExportMark) -> Result<String> {
    let suffix = mark.suffix();
    let save = |path: PathBuf, ext: &str, part: Option<&str>| -> Result<Vec<u8>> {
        let bytes = job
            .export_marked(ext, part, mark)
            .with_context(|| format!("exporting {}", path.display()))?;
        fs::File::create_new(&path)
            .and_then(|mut f| f.write_all(&bytes))
            .with_context(|| format!("writing {}", path.display()))?;
        Ok(bytes)
    };
    let parts = out.join("parts");
    if formats.iter().any(|f| f != "zip") {
        fs::create_dir(&parts).with_context(|| format!("creating {}", parts.display()))?;
    }
    for ext in ["step", "stl", "glb", "3mf", "zip"] {
        if !formats.iter().any(|f| f == ext) {
            continue;
        }
        if ext == "zip" {
            save(out.join(format!("bundle{suffix}.zip")), ext, None)?;
            if let Some(key) = job.report_key {
                let text = job.manifest["bom_text"]
                    .as_str()
                    .context("missing quantities")?;
                fs::File::create_new(out.join("bom.txt"))?.write_all(text.as_bytes())?;
                fs::File::create_new(out.join("bom.json"))?
                    .write_all(&serde_json::to_vec_pretty(&job.manifest[key])?)?;
            }
            if job.manifest["prototype_parts"].is_array() {
                save(out.join("prototype.zip"), "prototype", None)?;
            }
            continue;
        }
        save(out.join(format!("assembly{suffix}.{ext}")), ext, None)?;
        for part in job.assembly.parts.iter().filter(|p| !p.reference) {
            let id = part.id.as_str();
            ensure!(
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
                "unsafe part ID: {id}"
            );
            save(parts.join(format!("{id}{suffix}.{ext}")), ext, Some(id))?;
        }
    }
    save(out.join("config.json"), "json", None)?;
    let manifest = save(out.join("manifest.json"), "manifest", None)?;
    Ok(String::from_utf8(manifest)?)
}

fn inspect(mut input: impl std::io::Read) -> Result<Value> {
    let solids = Solid::read_step(&mut input, Default::default())?;
    ensure!(!solids.is_empty(), "STEP file contains no solids");
    let [mut lo, mut hi] = solids[0].bounding_box();
    let mut volume = 0.;
    let mut faces = 0;
    let mut measurements = Vec::with_capacity(solids.len());
    for solid in &solids {
        let [a, b] = solid.bounding_box();
        let v = solid.volume();
        let n = solid.iter_face().count();
        ensure!(
            a.is_finite() && b.is_finite() && v.is_finite(),
            "invalid STEP geometry"
        );
        lo = lo.min(a);
        hi = hi.max(b);
        volume += v;
        faces += n;
        measurements.push(json!({"bounds":[a.to_array(),b.to_array()],
            "dimensions":(b-a).to_array(), "volume_mm3":v, "faces":n}));
    }
    Ok(
        json!({"units":"mm","solids":solids.len(),"bounds":[lo.to_array(),hi.to_array()],
        "dimensions":(hi-lo).to_array(), "volume_mm3":volume,"faces":faces,
        "measurements":measurements}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrum::DVec3;
    use clap::CommandFactory;

    #[test]
    fn grammar_requires_a_source_and_destination() {
        Cli::command().debug_assert();
        for args in [
            "cad defaults",
            "cad defaults --preset foo",
            "cad validate",
            "cad interference",
            "cad generate --out out",
            "cad generate --model example",
            "cad generate --config design.json --model example --out out",
            "cad generate --config design.json --out out --format step,other",
        ] {
            assert!(
                Cli::try_parse_from(args.split_whitespace()).is_err(),
                "{args}"
            );
        }
    }

    #[test]
    fn interference_uses_resolved_occurrences() {
        let cli = Cli::try_parse_from(["cad", "interference", "chain.json", "--json"]).unwrap();
        assert!(cli.json && matches!(cli.command, Command::Interference { .. }));
        let design = serde_json::from_str(include_str!("../../../../examples/chain.json")).unwrap();
        let job = cad_documents::generate(&design, 1, Quality::Preview, || 0.).unwrap();
        let report = json!(job.interference());
        assert_eq!(report["instances"][1]["id"], "lower");
        assert_eq!(report["instances"][2]["id"], "upper");
        assert_eq!(report["pairs"].as_array().unwrap().len(), 6);
        assert_eq!(report["pairs"][0]["status"], "contact");
        assert_eq!(report["pairs"][1]["status"], "separation");
        assert_eq!(report["pairs"][3]["instances"], json!([1, 2]));
        assert_eq!(report["pairs"][3]["status"], "contact");
    }

    #[test]
    fn interference_includes_references_and_coincident_copies() {
        let mut design: Design =
            serde_json::from_str(include_str!("../../../../examples/attached.json")).unwrap();
        design.parameters["instances"][2]["attachment"]["parent_anchor"] = json!("left_hole");
        let job = cad_documents::generate(&design, 1, Quality::Preview, || 0.).unwrap();
        let report = job.interference();
        assert_eq!(report.candidates, 4);
        assert!(report.instances[3].reference);
        assert_eq!(report.pairs[2].finding, Finding::Contact);
        let Finding::Overlap { volume_mm3 } = report.pairs[3].finding else {
            panic!("coincident spacers: {:?}", report.pairs[3]);
        };
        assert!((volume_mm3 - job.assembly.parts[1].solid.volume()).abs() < 1e-8);
    }

    #[test]
    fn inspect_all_solids_in_world_coordinates() -> Result<()> {
        let a = Solid::cube(DVec3::ZERO, DVec3::ONE);
        let b = Solid::cube(DVec3::splat(2.), DVec3::splat(4.));
        let mut step = Vec::new();
        Solid::write_step([&a, &b], &mut step, Default::default())?;
        let info = inspect(step.as_slice())?;
        assert_eq!(info["solids"], 2);
        assert_eq!(info["faces"], 12);
        assert_eq!(info["measurements"].as_array().unwrap().len(), 2);
        assert!((info["volume_mm3"].as_f64().unwrap() - 9.).abs() < 1e-5);
        for axis in info["dimensions"].as_array().unwrap() {
            assert!((axis.as_f64().unwrap() - 4.).abs() < 1e-5);
        }
        Ok(())
    }
}
