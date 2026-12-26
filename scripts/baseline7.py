"""Run the M7 characterization against the working checkout in devenv shell."""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
from tempfile import mkdtemp

APPS = ("customizer", "cad-studio")


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def source_inputs():
    files = subprocess.check_output([
        "git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--",
        "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "justfile", "package*.json",
        "crates", "scripts", "web", "examples", "vendor/cadrum",
    ]).decode().split("\0")
    return {f: digest(Path(f)) for f in sorted(files) if f and Path(f).is_file()}


def check_outputs(dist):
    if dist.is_symlink():
        raise ValueError(f"unexpected asset symlink: {dist}")
    for name in (*APPS, "forms", "cad"):
        directory = dist / name
        if directory.is_symlink():
            raise ValueError(f"unexpected asset symlink: {directory}")
        for path in directory.rglob("*"):
            if path.is_symlink() or not (path.is_dir() or path.is_file() and path.stat().st_nlink == 1):
                raise ValueError(f"unsafe build destination: {path}")


def manifest(directory):
    files = {}
    for path in sorted(directory.rglob("*")):
        if path.is_symlink():
            raise ValueError(f"unexpected asset symlink: {path}")
        if path.is_file():
            files[str(path.relative_to(directory))] = digest(path)
    return files


def verify(root, *, archived=False):
    expected = json.loads((root / "matched.json").read_text())
    actual = manifest(root / "matched")
    apps = ("studio",) if archived else APPS
    for required in (*(f"dist/{app}/{app}_bg.wasm" for app in apps),
                     *(f"dist/{app}/engine-worker.js" for app in apps),
                     "dist/cad/cad_worker_bg.wasm", "dist/forms/forms_bg.wasm", "cad", "Cargo.lock"):
        if required not in expected:
            raise ValueError(f"incomplete baseline: {required}")
    for path in sorted(expected.keys() | actual.keys()):
        if expected.get(path) != actual.get(path):
            raise ValueError(f"matched asset mismatch: {path}")
    print("Matched files verified:", len(actual))


def freeze(root, started):
    # Keep the CLI and lockfile outside the static server.
    matched = root / "matched"
    matched.mkdir()
    for directory in (*APPS, "forms", "cad"):
        src = Path("dist") / directory
        if src.is_symlink():
            raise ValueError(f"unexpected asset symlink: {src}")
        base = "cad_worker" if directory == "cad" else directory
        required = {base + suffix for suffix in (".js", "_bg.wasm", ".d.ts", "_bg.wasm.d.ts")}
        if directory != "cad":
            required.update(("app.css", "index.html"))
        if directory in APPS:
            required.add("engine-worker.js")
        files = set(manifest(src))
        if required - files:
            raise ValueError(f"missing {directory} outputs: {required - files}")
        for name in files:
            if (src / name).stat().st_mtime_ns < started:
                raise ValueError(f"stale asset: {src / name}")
            if name not in required and not (name.startswith("snippets/") and name.endswith(".js")):
                raise ValueError(f"unexpected asset: {src / name}")
        shutil.copytree(src, matched / "dist" / directory)
    target = Path(os.getenv("CARGO_TARGET_DIR", "target"))
    shutil.copy2(target / "release/cad", matched / "cad")
    shutil.copy2("Cargo.lock", matched)
    (root / "matched.json").write_text(json.dumps(manifest(matched), indent=2) + "\n")
    verify(root)


def timings(root, *, reference=False):
    report = json.loads((root / "timing7.log").read_text())
    # Only earlier measurement references use the retired combined build.
    archived = reference and "studio" in report
    verify(root, archived=archived)
    apps = ("studio",) if archived else APPS
    dist = root / "matched/dist"
    expected = {p: h for p, h in manifest(dist).items() if p.split("/")[0] in (*apps, "cad")}
    if report["sha256"] != expected:
        raise ValueError("timing assets differ from frozen release")
    for key, path in (*((app, f"{app}/{app}_bg.wasm") for app in apps), ("worker", "cad/cad_worker_bg.wasm")):
        if report[key] != (dist / path).stat().st_size:
            raise ValueError(f"wrong {key} size")
    if len(report["samples"]) != 11:
        raise ValueError("expected 11 measured cycles")
    for key in ("dispatch", "preview", "prepare"):
        samples = [row[key] for row in report["samples"]]
        if not all(type(v) in (float, int) and math.isfinite(v) and v >= 0 for v in samples):
            raise ValueError(f"invalid {key} measurements")
        if median(samples) != report["medianMs"][key]:
            raise ValueError(f"wrong {key} median")
    return report


def compare(reference, candidate):
    print("Performance comparison only; check both results.json files separately.")
    old, new = timings(reference, reference=True), timings(candidate)
    for key in ("browser", "display"):
        if old[key] != new[key]:
            raise ValueError(f"incomparable {key}: {old[key]} vs {new[key]}")
    flagged = []
    for key in (*APPS, "worker"):
        before = old["studio"] if key in APPS and "studio" in old else old[key]
        print(key, before, "→", new[key], "bytes")
        if new[key] > before * 1.05:
            flagged.append(key)
    for key in ("dispatch", "preview", "prepare"):
        before, after = old["medianMs"][key], new["medianMs"][key]
        print(key, before, "→", after, "ms")
        if after > max(before * 1.20, before + 10):
            flagged.append(key)
    if flagged:
        raise SystemExit(f"Repeat and investigate: {flagged}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--verify", type=Path, help="check an existing run, no rebuild")
    mode.add_argument("--compare", type=Path, nargs=2, metavar=("BASELINE","CANDIDATE"),
                      help="compare sizes and medians from two existing runs")
    args = parser.parse_args()
    if args.compare:
        compare(*args.compare)
        return
    if args.verify:
        verify(args.verify)
        return
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        raise SystemExit("Require Python assertions")
    if Path(os.getenv("CARGO_TARGET_DIR","target")).resolve() != Path("target").resolve():
        raise SystemExit("Use the default target directory required by snapshot63.py")
    check_outputs(Path("dist"))
    Path("out").mkdir(exist_ok=True)
    root = Path(mkdtemp(prefix="m7-", dir="out")).resolve()
    print(root, flush=True)
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    inputs = source_inputs()
    env = os.environ.copy()
    for key in ("RESULTS", "DIST", "BASE", "CAD", "PRE_DIST", "READER_DIST", "M5_DIST",
                "M45_CONTROL", "ARCHIVED_646", "MULTI", "SHOTS"):
        env.pop(key, None)
    env.update(ACTION="build", WASM_NAMES="0")
    settings = {key: env.get(key) for key in ("ACTION", "WASM_NAMES", "ENGINE", "CARGO_NET_OFFLINE",
                "CHROME", "CHROME_ARGS", "SOFTWARE", "PYTHON", "RUSTFLAGS")}
    (root / "inputs.json").write_text(json.dumps(dict(head=head, files=inputs, settings=settings),
                                                indent=2) + "\n")
    results = {}

    def run(name, *command, **overrides):
        with (root / (name + ".log")).open("x") as log:
            try:
                code = subprocess.run(command, env=env | overrides, stdout=log,
                                      stderr=subprocess.STDOUT, timeout=1800).returncode
            except subprocess.TimeoutExpired:
                raise SystemExit(f"{name} timed out; inspect {root} before retrying")
        results[name] = dict(command=list(map(str, command)), exit=code)
        (root / "results.json").write_text(json.dumps(results, indent=2) + "\n")
        print("PASS" if code == 0 else "FAIL", name, flush=True)
        return code == 0

    run("negative-controls", "python3", "scripts/test_baseline7.py")
    for gate in ("studio-contract", "solid-contract", "viewport-check", "project-lint",
                 "project-native", "m5-native", "m55-native"):
        run(gate, "just", gate, RESULTS=str(root / gate))
    run("graphs", "python3", "scripts/graphs7.py")
    run("runtime-native", "scripts/verified.sh", "cargo", "test", "--locked", "--release",
        "-p", "cad-runtime", "--features", "native")
    check_outputs(Path("dist"))
    marker = root / "build-start"
    marker.touch()
    built = run("build", "just", "apps-build")
    forms = run("forms", "sh", "scripts/ui.sh", "forms")
    if not (built and forms):
        raise SystemExit("W incomplete; browser runs require matched assets")
    freeze(root, marker.stat().st_mtime_ns)
    env["DIST"] = str(root / "matched/dist")
    env["CAD"] = str(root / "matched/cad")
    # Several historical suites resolve this path directly, even with CAD set.
    def check_cli():
        if digest(Path("target/release/cad")) != digest(Path(env["CAD"])):
            raise ValueError("working CLI differs from the frozen build")
    check_cli()
    reader = env.get("PYTHON", "python3")
    fixtures = root / "manufacturing"
    if run("timing7", "node", "scripts/timing7.mjs"):
        timings(root)
    run("css-safety", "python3", "scripts/css_safety7.py")
    run("independent7", "python3", "scripts/independent7.py", root / "independent7")
    if run("isolated7", "node", "scripts/isolated7.mjs", root / "isolated7"):
        run("isolated-reader", reader, "scripts/verify_isolated7.py", root / "isolated7")
    if run("manufacturing", "python3", "scripts/manufacturing7.py", fixtures):
        run("mount", reader, "scripts/verify1.py", "--require-lib3mf", fixtures / "mount/bundle.zip")
        run("attached", reader, "scripts/verify3.py", "attached", "examples/attached.json", fixtures / "attached")
        run("reference", reader, "scripts/verify_reference3.py", fixtures / "reference/bundle.zip")
        run("stock7", "node", "scripts/stock7.mjs", fixtures)
        run("assembly7", "just", "assembly-check", fixtures, root / "assembly7")
    (root / "worker4").mkdir()
    run("worker4", "node", "scripts/worker4.mjs", env["DIST"], RESULTS=str(root / "worker4"))
    for name in ("routes7", "mixed7", "studio-ux", "drag7"):
        run(name, "node", f"scripts/{name}.mjs")
    for name in ("switch7", "slots7", "rejection7", "assembly-reject7", "placement-read7", "new-solid7"):
        run(name, "node", f"scripts/{name}.mjs", root / name)
    run("forms-browser", "node", "scripts/forms1.mjs", RESULTS=str(root / "forms-browser"))
    run("forms-washer", "node", "scripts/slices2.mjs", RESULTS=str(root / "forms-washer"))
    # Exercise the entire configuration suite with no CAD Studio files served.
    custom = str(root / "isolated7/customizer/site")
    for gate in ("project-browser", "m55-browser", "m5-check", "follow-risk"):
        run(gate, "just", gate, RESULTS=str(root / gate), DIST=custom)
    run("prepare7", "just", "prepare-check", root / "prepare7")
    if run("rack", "node", "scripts/subrack4.mjs", "tour", custom, RESULTS=str(root / "rack")):
        run("rack-reader", reader, "scripts/verify4.py", root / "rack")
    env["DIST"] = str(root / "isolated7/cad-studio/site")
    for gate in ("editor-ui", "editor-faults", "editor-storage", "studio-snapshots"):
        if run(gate, "just", gate, root / gate) and gate == "editor-ui":
            run("editor-readers", "just", "editor-readers", root / gate)
    solid = root / "solid"
    if run("replay", "just", "solid-replay", solid) and run("native", "just", "solid-native", solid):
        check_cli()
        if run("worker", "node", "scripts/solid61.mjs", solid):
            run("geometry", "just", "solid-readers", solid)
        run("storage", "node", "scripts/storage61.mjs", solid)
    check_cli()
    verify(root)
    if source_inputs() != inputs:
        raise SystemExit("Candidate sources changed during verification")
    if any(row["exit"] for row in results.values()):
        raise SystemExit(f"See {root}/results.json and individual logs")


if __name__ == "__main__":
    main()
