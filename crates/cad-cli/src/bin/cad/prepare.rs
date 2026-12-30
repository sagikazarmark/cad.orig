use super::{
    Checked, error,
    project::{bytes, id, save},
};
use cad_documents::fit::{self, Fit};
use cad_documents::project::Project;
use cad_kit::Quality;
use cad_prepare::{Plan, Profile, kernel::Material, mm, ticks};
use cad_project::PROJECT_BYTES;
use clap::Subcommand;
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Subcommand)]
pub(super) enum Action {
    /// Create from a loose design or rearrange a private project.
    Arrange {
        file: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long,value_parser=["a1","generic"],conflicts_with="bed")]
        printer: Option<String>,
        /// Width, depth and height in mm.
        #[arg(long, value_delimiter = ',', num_args = 3)]
        bed: Option<Vec<f64>>,
        #[arg(long)]
        gap: Option<f64>,
        #[arg(long)]
        edge: Option<f64>,
        /// Preserve matching quantities and clear placements for changed geometry.
        #[arg(long)]
        review: bool,
        /// Permit losing superseded copies, resetting changed parts to one.
        #[arg(long, requires = "review")]
        reset_changed: bool,
    },
    Inspect {
        file: PathBuf,
    },
    /// Model a centered geometry import onto the same physical bed (all plates by default).
    Predict {
        file: PathBuf,
        #[arg(long)]
        plate: Option<u32>,
    },
    Validate {
        file: PathBuf,
    },
    Export {
        file: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, required_unless_present = "all", conflicts_with = "all")]
        plate: Option<u32>,
        /// All nonempty plates in a geometry-only ZIP.
        #[arg(long)]
        all: bool,
        /// Accept predicted import violations only. Exports the original positions.
        #[arg(long)]
        accept_recentering: bool,
        /// Export a marked test prototype despite known fit conflicts.
        #[arg(long)]
        accept_fit_conflict: bool,
        /// Export a marked test prototype when pair checks are inconclusive.
        #[arg(long)]
        accept_unchecked_fit: bool,
    },
}
fn execute(action: Action) -> Result<Value, String> {
    let path = match &action {
        Action::Arrange { file, .. }
        | Action::Inspect { file }
        | Action::Predict { file, .. }
        | Action::Validate { file }
        | Action::Export { file, .. } => file,
    };
    let buf = bytes(path, PROJECT_BYTES)?;
    cad_input::preflight(&buf, PROJECT_BYTES).map_err(|d| d.message)?;
    let mut project = if matches!(action, Action::Arrange { .. })
        && serde_json::from_slice::<Value>(&buf).is_ok_and(|v| v.get("project_version").is_none())
    {
        cad_input::preflight(&buf, cad_input::DESIGN_BYTES).map_err(|d| d.message)?;
        Project::new(
            id()?,
            "Manufacturing",
            id()?,
            "Design",
            serde_json::from_slice(&buf).map_err(|_| "Invalid design")?,
        )?
    } else {
        Project::parse(&buf)?
    };
    let doc = project.current();
    let job = cad_documents::generate(&doc.design, 1, Quality::Preview, || 0.)
        .map_err(|_| "Cannot generate manufacturing solids")?;
    let material = Material::measure(&job).map_err(|_| "Cannot measure manufacturing solids")?;
    let stock = material.stock();
    let fit = if let Some(size) = doc.hardware_mm {
        fit::hardware(&doc.design, size.map(Some), "Saved")
    } else if doc.design.model == "assembly" {
        fit::assembly(&doc.design, &json!(job.interference().pairs))
    } else {
        Fit::NotRequested
    };
    let mut plan = match &doc.plan {
        Some(p) => p.clone(),
        None if matches!(action, Action::Arrange { .. }) => {
            Plan::seed(stock, doc.id.clone(), doc.revision)
        }
        None => return Err("No plan on active document".into()),
    };
    let mut review = None;
    if !plan.matches(stock, &doc.id, doc.revision) {
        if let Action::Arrange {
            review: true,
            reset_changed,
            ..
        } = action
        {
            let before = plan.copies.iter().filter(|c| c.included).count();
            let original = plan.next_copy;
            let previous = plan.copies.len();
            plan.review_source(stock, doc.revision, !reset_changed)?;
            let after = plan.copies.iter().filter(|c| c.included).count();
            let removed = previous - plan.copies.iter().filter(|c| c.id < original).count();
            if !reset_changed && removed > 0 {
                return Err(format!(
                    "Review would replace or remove {removed} copies ({before} included → {after}). Review in Prepare or use --review --reset-changed to reset changed parts to one."
                ));
            }
            review = Some(
                json!({"included_before":before,"included_after":after,"removed":removed,"reset_changed":reset_changed}),
            );
        } else {
            return Err("Stale plan: review source before arranging with --review".into());
        }
    }
    let mut partial = false;
    match action {
        Action::Arrange {
            out,
            bed,
            printer,
            gap,
            edge,
            ..
        } => {
            if let Some(name) = printer {
                plan.profile = if name == "a1" {
                    Profile::default()
                } else {
                    Profile::rectangular("Generic", [220000, 220000, 250000])
                }
            }
            if let Some(values) = bed {
                let mut dims = [0; 3];
                for (n, v) in dims.iter_mut().zip(values) {
                    *n = ticks(v, false).ok_or("Invalid bed")?
                }
                plan.profile = Profile::rectangular("Custom", dims)
            }
            if let Some(d) = edge {
                plan.profile.edge = ticks(d, true).ok_or("Invalid edge")?
            }
            if let Some(d) = gap {
                plan.profile.gap = ticks(d, true).ok_or("Invalid gap")?
            }
            plan.arrange(stock, None)?;
            project.save_plan(plan.clone())?;
            save(
                &out,
                "project.cadproject.json",
                project.encode()?.as_bytes(),
            )?;
        }
        Action::Predict { plate, .. } => {
            return Ok(json!({
                "assumption":"Same physical bed, centered group per file; external placement may differ",
                "bed_mm":plan.profile.bed.map(mm),"prediction":plan.import_check(stock,plate),"fit":fit
            }));
        }
        Action::Export {
            plate,
            out,
            accept_recentering,
            accept_fit_conflict,
            accept_unchecked_fit,
            ..
        } => {
            let check = plan.import_check(stock, plate);
            if !check.source_errors.is_empty() {
                return Err(check.source_errors.join("; "));
            }
            if check.hazardous(plate) && !accept_recentering {
                return Err("Predicted recentering violation. Inspect with prepare predict; use --accept-recentering to export original positions.".into());
            }
            let mark = super::prototype_mark(&fit, accept_fit_conflict, accept_unchecked_fit)?;
            let data = material
                .export_marked(&job, &plan, plate, mark)
                .map_err(|_| "Manufacturing validation or serialization failed")?;
            partial = plate.is_some() && plan.copies.iter().any(|c| c.included && c.plate != plate);
            let suffix = fit.suffix();
            let name = plate.map_or_else(
                || format!("plates{suffix}.zip"),
                |p| format!("plate-{p:03}{suffix}.3mf"),
            );
            save(&out, &name, &data)?;
        }
        Action::Inspect { .. } => {}
        Action::Validate { .. } => {
            let errors = plan.errors(stock, None);
            if !errors.is_empty() {
                return Err(errors.join("; "));
            }
        }
    }
    let errors = plan.errors(stock, None);
    let copies=plan.copies.iter().map(|c|{
        let part=stock.part(c).unwrap();
        json!({"copy":c.id,"included":c.included,"plate":c.plate,"turn":c.turn,"locked":c.locked,
            "xy_mm":c.xy.map(mm),"size_mm":part.size.map(mm),"matrix":c.plate.map(|_|part.matrix(c))})
    }).collect::<Vec<_>>();
    let plates=plan.plates.iter().map(|p|json!({"plate":p,"quantity":plan.copies.iter().filter(|c|c.plate==Some(*p)).count()})).collect::<Vec<_>>();
    Ok(
        json!({"valid":errors.is_empty(),"partial":partial,"diagnostics":errors,"bed_mm":plan.profile.bed.map(mm),
        "prediction":plan.import_check(stock,None),"fit":fit,"review":review,
        "requested":copies.len(),"excluded":plan.copies.iter().filter(|c|!c.included).count(),
        "unplaced":plan.copies.iter().filter(|c|c.included&&c.plate.is_none()).count(),"plates":plates,"copies":copies}),
    )
}
pub(super) fn run(action: Action, machine: bool) -> Checked<()> {
    let result = execute(action).map_err(|e| error("prepare", e))?;
    if machine {
        println!("{result}")
    } else {
        println!("{result:#}")
    }
    Ok(())
}
