use anyhow::{Context, Result, ensure};
use std::{env, fs::File, io::Write, path::PathBuf};

mod probe;

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    ensure!(args.len() == 2, "usage: <executable> CASE OUTPUT.step");
    let case = args.next().unwrap();
    let case = case.to_str().context("case must be UTF-8")?;
    let path = PathBuf::from(args.next().unwrap());
    let step = probe::run(case)?;
    File::create_new(&path)
        .and_then(|mut file| file.write_all(&step))
        .with_context(|| format!("write {}", path.display()))
}
