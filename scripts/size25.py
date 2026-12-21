"""Reproduce the M2 attribution builds. Run in devenv shell from the repo root."""
from pathlib import Path
import hashlib
import json
import os
import re
import shutil
import subprocess as sp
import sys
import time
import tomllib

root = Path.cwd()
work = root / "out/size25"
results = root / "docs/m2.5/evidence/size"
base = root / "out/m25-base/dist"
dist = work / "dist"
target = "wasm32-unknown-unknown"
m2 = "78309fcdea99e786a17674e8d791828deab48ed8"
probes = list(tomllib.loads(Path("scripts/size25.toml").read_text())["features"])
apps = {"forms": "dioxus-parameters", "auto": "lab", "studio": "studio", "cad": "cad-worker"}
os.environ.update(CARGO_TARGET_DIR=str(work / "target"), CARGO_BUILD_JOBS="3", RAYON_NUM_THREADS="3")
for key in list(os.environ):
    if key.startswith("CARGO_PROFILE_RELEASE") or key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
        del os.environ[key]


def output(*args, cwd=work):
    return sp.check_output(args, cwd=cwd, text=True).strip()


def save(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare():
    work.mkdir(parents=True, exist_ok=True)
    if (work / "crates").exists():
        shutil.rmtree(work / "crates")
    if dist.exists():
        shutil.rmtree(dist)
    archive = sp.check_output(["git", "archive", m2, "Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
                               "crates", "web", "scripts", "examples", "package.json", "package-lock.json"])
    sp.run(["tar", "-xf", "-"], cwd=work, input=archive, check=True)
    assert "1.100.1" in output("rustc", "-V") and "0.2.130" in output("wasm-bindgen", "-V")
    lock = work / "Cargo.lock"
    initial = tomllib.loads(lock.read_text())
    info = {"commit": m2, "rustc": output("rustc", "-Vv"), "cargo": output("cargo", "-V"),
            "bindgen": output("wasm-bindgen", "-V"), "lock": sha(lock), "target": target,
            "profile": "Cargo release (workspace defaults)", "jobs": 3}
    pkg = work / "crates/size25"
    (pkg / "src").mkdir(parents=True)
    shutil.copy("scripts/size25.toml", pkg / "Cargo.toml")
    shutil.copy("scripts/size25.rs", pkg / "src/main.rs")
    output("cargo", "tree", "--offline", "--target", target, "-p", "size25")
    final = tomllib.loads(lock.read_text())
    info["probeLock"] = sha(lock)
    [info["added"]] = [p for p in final["package"] if p["name"] == "size25"]
    final["package"].remove(info["added"])
    assert initial == final, "dependency pin or graph changed"
    save(results / "build.json", info)


history = {"m1": "bc13a41551fd8d6a239ae3e84d3fa26e6395305d",
           "migration": "9374003ee6b255229c0d5099f3e020f1c0b065cc"}


def graph(name, cwd=work):
    args = ["-p", "studio" if name in history else apps.get(name, "size25")]
    if name in probes:
        args += ["--features", name]
    if name == "auto":
        args += ["--no-default-features", "--features", "webgpu,webgl"]
    args += ["--locked", "--target", target]
    tree = output("cargo", "tree", *args, "-e", "normal,no-proc-macro", "--prefix", "none",
                  "--format", "{p}|{f}", cwd=cwd)
    lines = sorted({re.sub(r" \(.+?\)", "", s.removesuffix(" (*)")) for s in tree.splitlines()})
    (work / f"{name}.tree").write_text("\n".join(lines))
    return args


def historical(name, out):
    # Additional link-only checks bracketing the migration checkpoint.
    cwd = work / name
    if cwd.exists():
        shutil.rmtree(cwd)
    cwd.mkdir()
    archive = sp.check_output(["git", "archive", history[name], "Cargo.lock", "Cargo.toml",
                               "rust-toolchain.toml", "crates"])
    sp.run(["tar", "-xf", "-"], cwd=cwd, input=archive, check=True)

    def pins(directory):
        return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
                for p in tomllib.loads((directory / "Cargo.lock").read_text())["package"]}

    assert pins(cwd) <= pins(work)
    args = graph(name, cwd)
    sp.run(["cargo", "build", "--release", *args, "--bin", "studio"], cwd=cwd, check=True)
    sp.run(["wasm-bindgen", "--target", "web", "--out-dir", out,
            work / "target" / target / "release/studio.wasm"], cwd=cwd, check=True)


def build(name):
    print(name, flush=True)
    out = dist / name
    if out.exists():
        shutil.rmtree(out)
    if name in history:
        historical(name, out)
        return
    args = graph(name)
    if name in apps:
        shutil.copytree(base / name, out)
        return
    start = time.monotonic()
    sp.run(["cargo", "build", "--release", *args], cwd=work, check=True)
    cargo = time.monotonic()
    wasm = work / "target" / target / "release/size25.wasm"
    sp.run(["wasm-bindgen", "--target", "web", "--out-dir", out, wasm], cwd=work, check=True)
    bindgen = time.monotonic()
    save(work / f"{name}.time", {"cargo_s": round(cargo-start, 3), "bindgen_s": round(bindgen-cargo, 3)})
    html = (work / "web/forms.html").read_text().replace("./forms.js", "./size25.js")
    (out / "index.html").write_text(html)
    shutil.copy(base / "studio/app.css", out)


def graphs():
    # Factor repeated rows (identical version/features) across the matrix.
    by_line = {}
    duplicates = {}
    names = probes + list(apps) + list(history)
    for name in names:
        versions = {}
        for line in (work / f"{name}.tree").read_text().splitlines():
            by_line.setdefault(line, []).append(name)
            crate, version = line.split("|")[0].split()
            versions.setdefault(crate, set()).add(version)
        duplicates[name] = {k: sorted(v) for k, v in versions.items() if len(v) > 1}
    table = ["crate version|features|builds (* = all)"]
    for line, builds in sorted(by_line.items()):
        table.append(line + "|" + (",".join(builds) if builds != names else "*"))
    (results / "features.txt").write_text("\n".join(table) + "\n")
    held = [p for p in probes if p.startswith("held-")]
    for line, builds in by_line.items():
        if not line.startswith("size25 ") and set(held).intersection(builds):
            assert set(held).issubset(builds), (line, builds)
    save(results / "duplicates.json", duplicates)
    save(results / "incremental.json", {p: json.loads((work / f"{p}.time").read_text()) for p in probes})


if __name__ == "__main__":
    results.mkdir(parents=True, exist_ok=True)
    if not sys.argv[1:]:
        prepare()
    for name in sys.argv[1:] or probes + list(apps) + list(history):
        assert name in probes + list(apps) + list(history)
        build(name)
    graphs()
