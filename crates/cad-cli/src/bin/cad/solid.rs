use super::{Checked, Design, PathBuf, Subcommand, error, json, load, project};
use cad_solid::{Command, Document, Evaluation, Session, Trace};

#[path = "solid/preview.rs"]
mod preview;

#[derive(Subcommand)]
pub(super) enum Action {
    #[command(hide = true)]
    CheckCandidate {
        #[arg(long)]
        evaluate: bool,
    },
    Explain {
        file: PathBuf,
    },
    /// Resolve a human expression without changing the source.
    Expression {
        file: PathBuf,
        text: String,
    },
    /// Apply one revision-zero command.
    Apply {
        file: PathBuf,
        command: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Replay from revision zero (default: the catalog cube).
    Replay {
        transcript: PathBuf,
        #[arg(long)]
        source: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        /// Report work and volume. Only non-profile edits can save failed builds as intent.
        #[arg(long)]
        evaluate: bool,
    },
}
fn open(path: PathBuf) -> Checked<Document> {
    cad_documents::open_solid(&load(&path)?).map_err(|d| vec![d])
}
pub(super) fn run(action: Action) -> Checked<()> {
    let (source, path, out, single, evaluate) = match action {
        Action::CheckCandidate { evaluate } => return preview::worker(evaluate),
        Action::Explain { file } => {
            let doc = open(file)?;
            let plan = doc.compile().map_err(|d| vec![d])?;
            let frames = doc.frames().map_err(|d| vec![d])?;
            println!(
                "{:#}",
                json!({"plan":plan,"frames":frames,"evaluated":[],"kernel_calls":0})
            );
            return Ok(());
        }
        Action::Expression { file, text } => {
            let doc = open(file)?;
            let expr = doc.parse_expression(&text).map_err(|d| vec![d])?;
            let (unit, value) = doc.evaluate_expression(&expr).map_err(|d| vec![d])?;
            println!(
                "{:#}",
                json!({"expr":expr,"unit":unit,"value":value,"display":doc.display_expression(&expr).map_err(|d|vec![d])?})
            );
            return Ok(());
        }
        Action::Apply { file, command, out } => (open(file)?, command, out, true, false),
        Action::Replay {
            transcript,
            source,
            out,
            evaluate,
        } => (
            source.map(open).transpose()?.unwrap_or_default(),
            transcript,
            out,
            false,
            evaluate,
        ),
    };
    let bytes =
        project::bytes(&path, cad_input::DESIGN_BYTES).map_err(|s| error("edit.read", s))?;
    let commands = Command::parse(&bytes, single).map_err(|d| vec![d])?;
    let mut session = Session::new(source).map_err(|d| vec![d])?;
    let mut cached_volume = None;
    let mut rows = vec![];
    let mut failure = None;
    for (index, c) in commands.into_iter().enumerate() {
        let mut candidate = session.clone();
        let change = candidate.apply(c).map_err(|mut d| {
            d.message = format!("Command {index}: {}", d.message);
            vec![d]
        })?;
        // The evaluation row caches the previous successful volume by signature.
        // The safety preview is always fresh, even on a hit or a history restore.
        if change.geometry_changed || !change.plan.can_reuse_evaluation() {
            cached_volume = None;
        }
        let mut report = cached_volume.map(|volume| (Trace::default(), Ok(volume)));
        if session.document().has_profiles() || candidate.document().has_profiles() {
            let checked = preview::check(candidate.document(), evaluate && report.is_none())
                .map_err(|mut issues| {
                    for d in &mut issues {
                        d.message = format!("Command {index}: {}", d.message);
                    }
                    issues
                })?;
            if let Some((trace, volume)) = checked {
                report = Some((trace, Ok(volume)));
            }
        } else if evaluate && report.is_none() {
            report = Some(Evaluation::default().evaluate(candidate.document(), false));
        }
        session = candidate;
        let mut row = json!({"revision":change.revision,"affected":change.affected,"signature":change.plan.signature,"geometry_changed":change.geometry_changed});
        if let Some((trace, result)) = report {
            cached_volume = result
                .as_ref()
                .ok()
                .copied()
                .filter(|_| change.plan.selections.is_empty());
            row["work"] = json!(trace);
            failure = result.as_ref().err().cloned();
            row["build"] = json!(result);
        }
        rows.push(row);
    }
    let data = serde_json::to_vec_pretty(&Design::new(session.document())).unwrap();
    project::save(&out, "design.json", &data).map_err(|e| error("edit.save", e))?;
    println!(
        "{:#}",
        json!({"accepted":session.revision(),"saved":"design.json","changes":rows})
    );
    if let Some(d) = failure {
        return Err(vec![d]);
    }
    Ok(())
}
