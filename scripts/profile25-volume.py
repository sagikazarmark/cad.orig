"""Isolated test of using the exact validation volume in the same job's manifest."""

import argparse
import io
import json
from pathlib import Path
import shutil
import statistics
import subprocess
import tarfile
import tempfile

from profile25 import BASE


def candidate(root):
    shutil.copy("scripts/profile25-volume.rs", root / "crates/generators/examples/volume.rs")
    path = root / "crates/cad-kit/src/lib.rs"
    text = path.read_text()
    changes = {
        "mod cache;": """mod cache;
            thread_local! { pub static REUSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
        """,
        "fn validate(&self) -> Result<()> {": """fn validate(&self) -> Result<Vec<f64>> {
            let mut volumes = Vec::with_capacity(self.parts.len());""",
        "&& p.solid.volume() > 0.": """&& {
            let volume = p.solid.volume();
            volumes.push(volume);
            volume > 0.
        }""",
        "Ok(())": "Ok(volumes)",
        "assembly.validate()?;": "let volumes = assembly.validate()?;",
        ".zip(&meshes).map(|(p,m)|{": """.zip(&meshes).zip(volumes).map(|((p,m),volume)|{
            let reported = if REUSE.get() { volume } else { p.solid.volume() };""",
        '"volume_mm3":p.solid.volume()': '"volume_mm3":reported',
    }
    for old, new in changes.items():
        if text.count(old) != 1:
            raise RuntimeError(f"Expected one location for {old!r}")
        text = text.replace(old, new)
    path.write_text(text)


def run(output):
    target = Path("target").resolve()
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as temp:
        root = Path(temp)
        source = subprocess.check_output(["git", "archive", BASE, "crates", "Cargo.toml",
                                          "Cargo.lock", "examples/mount.json"])
        with tarfile.open(fileobj=io.BytesIO(source)) as archive:
            archive.extractall(root, filter="data")
        candidate(root)
        with (root / "Cargo.toml").open("a") as manifest:
            manifest.write('\n[profile.profile25]\ninherits = "release"\n')
        subprocess.run(["scripts/verified.sh", "cargo", "build", "--manifest-path", root / "Cargo.toml",
                        "--locked", "--profile", "profile25", "-j2", "-p", "generators", "--features",
                        "kernel,serde_json/float_roundtrip", "--example", "volume", "--target-dir", target],
                       check=True)
        with output.open("w") as stream:
            subprocess.run([target / "profile25/examples/volume"], stdout=stream, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--summary", action="store_true", help="only summarize existing volume.jsonl")
    args = parser.parse_args()
    output = args.output / "volume.jsonl"
    if not args.summary:
        output.parent.mkdir(exist_ok=True, parents=True)
        run(output)
    rows = [json.loads(line) for line in output.read_text().splitlines()]
    assert len(rows) == 55 and all(row["equal_output"] for row in rows)
    print("Matched native generation in ms; median / nearest-rank p95")
    for model in ["nuc-rackmount", "assembly"]:
        samples = [s for s in rows if s["warm"] and s["model"] == model]
        assert len(samples) == 20
        print(model)
        for key in ["control", "reuse", "saving"]:
            times = sorted(s[key] for s in samples)
            print(f"{key}: {statistics.median(times):.3f} / {times[18]:.3f}")
