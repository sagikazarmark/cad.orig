use super::{Checked, Design, PathBuf, Subcommand, error, json, load, project};
use generators::solid_part::{Command, Document, Evaluation, Session};

#[derive(Subcommand)]
pub(super) enum Action {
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
        /// Also evaluate each accepted revision. Failures are saved as editable intent.
        #[arg(long)]
        evaluate: bool,
    },
}
fn open(path: PathBuf) -> Checked<Document> {
    Document::open(&load(&path)?).map_err(|d| vec![d])
}
pub(super) fn run(action: Action) -> Checked<()> {
    let (source, path, out, single, evaluate) = match action {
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
    let bytes = project::bytes(&path, 1_048_576).map_err(|s| error("edit.read", s))?;
    generators::preflight(&bytes, 1_048_576).map_err(|d| vec![d])?;
    let commands: Vec<Command> = if single {
        serde_json::from_slice(&bytes).map(|c| vec![c])
    } else {
        serde_json::from_slice(&bytes)
    }
    .map_err(|e| error("edit.syntax", e.to_string()))?;
    if !(1..=128).contains(&commands.len()) {
        return Err(error("edit.length", "Use 1–128 commands"));
    }
    let mut session = Session::new(source).map_err(|d| vec![d])?;
    let mut live = Evaluation::default();
    let mut rows = vec![];
    let mut failure = None;
    for (index, c) in commands.into_iter().enumerate() {
        let change = session.apply(c).map_err(|mut d| {
            d.message = format!("Command {index}: {}", d.message);
            vec![d]
        })?;
        let mut row = json!({"revision":change.revision,"affected":change.affected,"signature":change.plan.signature,"geometry_changed":change.geometry_changed});
        if evaluate {
            let (trace, result) = live.evaluate(session.document(), false);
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
