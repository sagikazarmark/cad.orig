"""Rebuild each UI from a checkout with the other application removed."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

from baseline7 import APPS, digest, manifest, source_inputs
from extend7 import snapshot
from graphs7 import WASM, check


def build(root, app, inputs):
    sibling, = set(APPS) - {app}
    work = root / app
    work.mkdir()
    for name, sha in inputs.items():
        if name.startswith(f"crates/{sibling}/") or name == f"web/{sibling}.html":
            continue
        path = work / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if Path(name).resolve() != Path.cwd() / name:
            raise ValueError(f"Unexpected input link: {name}")
        shutil.copy2(name, path)
        assert digest(path) == sha
    assert not (work / "crates" / sibling).exists()
    assert not (work / f"web/{sibling}.html").exists()
    (work / "node_modules").symlink_to(Path.cwd() / "node_modules", target_is_directory=True)

    # Cargo requires the lock to match the wildcard workspace. Remove only
    # the excluded first-party member, keeping every registry entry exact.
    lock = work / "Cargo.lock"
    text = lock.read_text()
    packages = tomllib.loads(text)["package"]
    removed, = (p for p in packages if p["name"] == sibling and "source" not in p)
    blocks = text.split("[[package]]\n")
    lock.write_text("[[package]]\n".join(b for b in blocks if not b.startswith(f'name = "{sibling}"\n')))
    assert tomllib.loads(lock.read_text())["package"] == [p for p in packages if p != removed]
    staged = snapshot(work)
    assert staged == {name: digest(lock) if name == "Cargo.lock" else sha
                      for name, sha in inputs.items()
                      if not name.startswith(f"crates/{sibling}/") and name != f"web/{sibling}.html"}
    env = os.environ.copy()
    env.pop("CARGO_TARGET_DIR", None)
    env["WASM_NAMES"] = "0"
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "--target", WASM, "-p", app,
        "-e", "normal,build,dev", "--prefix", "depth", "--format", "\t{p}\t{f}",
    ], text=True, cwd=work, env=env)
    graph = check(app, None, tree, work)
    assert sibling not in graph["edges"]
    # A fresh target excludes cached local packages; keep only final assets.
    target = work / "target"
    for name in ("registry", "git"):
        cache = Path("target/worker/cargo") / name
        if cache.is_dir():
            shutil.copytree(cache, target / "worker/cargo" / name)
    env["OCCT_CACHE"] = str(Path(env.get("OCCT_CACHE", "target/occt-cache")).resolve())
    env["ACTION"] = "build"
    subprocess.run(["just", f"{app}-build"], check=True, cwd=work, env=env)
    assert staged == snapshot(work)
    assert {p.name for p in (work / "dist").iterdir()} == {app, "cad"}
    worker = manifest(work / "dist/cad")
    assert worker and worker == manifest(Path(os.environ["DIST"]) / "cad")
    files = manifest(work / "dist" / app)
    expected = manifest(Path(os.environ["DIST"]) / app)
    diff = [p for p in sorted(files.keys() | expected.keys()) if files.get(p) != expected.get(p)]
    result = dict(omitted=sibling, lock=digest(lock), graph=graph, files=files, worker=worker, differences=diff)
    (work / "report.json").write_text(json.dumps(result, indent=2) + "\n")
    assert files and not diff, (app, diff)
    shutil.rmtree(target)
    print(app, "built without", sibling, "and matched", len(files), "assets", flush=True)


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2 or not os.environ.get("DIST"):
        raise SystemExit("DIST=matched/dist python3 scripts/independent7.py FRESH_DIR (assertions required)")
    root = Path(sys.argv[1]).resolve()
    root.mkdir()
    inputs = source_inputs()
    for app in APPS:
        build(root, app, inputs)
    assert inputs == source_inputs()
    (root / "inputs.json").write_text(json.dumps(inputs, indent=2) + "\n")
