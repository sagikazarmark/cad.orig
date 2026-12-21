"""Screen Studio-only release options in an archived M2 tree with dist/ built."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time


def run(*cmd, **kwargs):
    start = time.monotonic()
    subprocess.run(cmd, **kwargs, check=True)
    return round(time.monotonic() - start, 2)


strip = Path(__file__).with_name("strip25.mjs").resolve()
root = Path(sys.argv[1]).resolve()
os.chdir(root)
dest = root / "out/profiles"
dest.mkdir(exist_ok=True, parents=True)
report = {}
target = root / "target"
wasm = "studio_bg.wasm"
opt = os.getenv("WASM_OPT", "wasm-opt")
print(subprocess.check_output([opt, "--version"], text=True))
for name, level, lto in [("default", None, None), ("s-fat", "s", "fat"),
                         ("z-fat", "z", "fat"), ("s", "s", "false"),
                         ("3-fat", "3", "fat")]:
    path = dest / name / "studio"
    shutil.copytree("dist/studio", path, dirs_exist_ok=True)
    row = report[name] = {}
    if level:
        env = dict(os.environ, CARGO_TARGET_DIR=str(target),
                   CARGO_PROFILE_RELEASE_OPT_LEVEL=level, CARGO_PROFILE_RELEASE_LTO=lto)
        row["build_s"] = run("cargo", "build", "--release", "--locked", "--target",
                             "wasm32-unknown-unknown", "-p", "studio", "--bin", "studio", env=env)
        shutil.rmtree(path / "snippets")
        row["bindgen_s"] = run("wasm-bindgen", "--target", "web", "--out-dir", path,
                               target / "wasm32-unknown-unknown/release/studio.wasm")
    optimized = dest / (name + "-oz") / "studio"
    shutil.copytree(path, optimized, dirs_exist_ok=True)
    row["binaryen_s"] = run(opt, "-Oz", path / wasm, "-o", optimized / wasm)
    for folder in (path, optimized):
        row[folder.parent.name] = json.loads(subprocess.check_output([
            "node", "-e", """
            const b=require('node:fs').readFileSync(process.argv[1]);
            const m=new WebAssembly.Module(b);
            console.log(JSON.stringify({bytes:b.length,gzip9:require('node:zlib').gzipSync(b,{level:9}).length,
              exports:WebAssembly.Module.exports(m).map(x=>x.name).sort()}));
            """, folder / wasm]))
    assert row[name + "-oz"]["exports"] == row[name]["exports"]
    run("node", strip, path.parent, dest / (name + "-strip"), "studio/studio",
        env=dict(os.environ, MAKE_VARIANT="1"))
    print(name, row[name]["gzip9"], row[name + "-oz"]["gzip9"], flush=True)
    (dest / "report.json").write_text(json.dumps(report, indent=2) + "\n")

env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_PROFILE_RELEASE_OPT_LEVEL="s",
           CARGO_PROFILE_RELEASE_LTO="fat")
run("cargo", "--config", "profile.release.package.preview.opt-level=3",
    "--config", "profile.release.package.bvh.opt-level=3",
    "--config", "profile.release.package.glam.opt-level=3",
    "build", "--release", "--locked", "--target", "wasm32-unknown-unknown",
    "-p", "studio", "--bin", "studio", env=env)
for variant, flags in [("hybrid", ["--remove-name-section"]), ("hybrid-named", [])]:
    path = dest / variant / "studio"
    path.mkdir(parents=True, exist_ok=True)
    for file in ("index.html", "app.css", "engine-worker.js"):
        shutil.copy(Path("dist/studio") / file, path)
    run("wasm-bindgen", "--target", "web", *flags, "--out-dir", path,
        target / "wasm32-unknown-unknown/release/studio.wasm")
run("node", strip, dest / "hybrid-named", dest / "hybrid", "studio/studio")
