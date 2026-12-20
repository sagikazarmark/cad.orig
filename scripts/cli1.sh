#!/bin/sh
# Run from the repository root in the development shell.
set -eu
scripts/verified.sh cargo build --locked --release -p cad-cli --bins
python3 - "${CARGO_TARGET_DIR:-target}/release" <<'PY'
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

bin_dir = Path(sys.argv[1])
cad = bin_dir / "cad"

def run(*args, status=0):
    p = subprocess.run([cad, *args, "--json"], capture_output=True, text=True)
    assert p.returncode == status, (args, p.returncode, p.stdout, p.stderr)
    result = json.loads(p.stderr if status else p.stdout)
    if status:
        assert not result["valid"]
        assert any(not d["warning"] and d["code"] and d["message"]
                   for d in result["diagnostics"])
    return result

Path("out").mkdir(exist_ok=True)
root = Path(tempfile.mkdtemp(prefix="cli1-", dir="out"))
print("CLI checks:", root, flush=True)
models = run("list")
assert models and len(models) == len({model["id"] for model in models})
run("schema", "no-such-model", status=1)
for model in models:
    name = model["id"]
    config = run("defaults", name)
    assert config["model"] == name and config["model_version"] == model["version"]
    assert run("schema", "--model", name)["default"] == config["parameters"]
    assert run("describe", name)["defaults"] == config
    path = root / f"{name}.json"
    for preset, document in run("presets", name):
        assert run("defaults", name, "--preset", preset) == document
        path.write_text(json.dumps(document))
        assert run("validate", path)["valid"]
    path.write_text(json.dumps(config))
    assert run("validate", "--config", path)["valid"]

    dest = root / name
    manifest = run("generate", "--config", path, "--out", dest)
    assert manifest == json.loads((dest / "manifest.json").read_bytes())
    assert json.loads((dest / "config.json").read_bytes()) == config == manifest["configuration"]
    assert run("validate", dest / "config.json")["valid"]
    with zipfile.ZipFile(dest / "bundle.zip") as bundle:
        assert bundle.namelist() and bundle.testzip() is None
        assert json.loads(bundle.read("config.json")) == config
        assert json.loads(bundle.read("manifest.json")) == manifest
    parts = manifest["parts"]
    printable = [p for p in parts if not p["reference"]]
    assert printable
    for stem in [dest / "assembly", *(dest / "parts" / p["id"] for p in printable)]:
        for fmt in ["step", "stl", "glb", "3mf"]:
            artifact = stem.with_suffix("." + fmt)
            assert artifact.stat().st_size > 0
        with zipfile.ZipFile(stem.with_suffix(".3mf")) as package:
            assert package.testzip() is None
    for part in printable:
        info = run("inspect", dest / "parts" / (part["id"] + ".step"))
        assert math.isclose(info["volume_mm3"], part["volume_mm3"], rel_tol=1e-4)
    info = run("inspect", dest / "assembly.step")
    placed = [parts[i["part"]] for i in manifest["instances"] if not parts[i["part"]]["reference"]]
    assert info["units"] == "mm" and info["solids"] == len(placed) == len(info["measurements"])
    assert math.isclose(info["volume_mm3"], sum(p["volume_mm3"] for p in placed), rel_tol=1e-4)
    print(name, info["solids"], "STEP solids", info["dimensions"], "mm", flush=True)

invalid = root / "invalid.json"
for text in ["{", "{}", json.dumps({**config, "model_version": 0}),
             json.dumps({**config, "model": "no-such-model"}),
             json.dumps({**config, "parameters": {"unexpected": 3}})]:
    invalid.write_text(text)
    a = run("validate", invalid, status=1)
    b = run("generate", "--config", invalid, "--out", root / "bad", status=1)
    assert a == b and not (root / "bad").exists()
run("validate", root / "missing.json", status=1)

# An edited design with warnings, repeated printable parts and reference geometry.
rack = run("defaults", "nuc-rackmount")
edited = root / "edited.json"
rack["parameters"].update(device="nuc8", spacers=True, show_devices=True, side_clearance=0.6)
edited.write_text(json.dumps(rack))
warnings = run("validate", edited)["diagnostics"]
assert any(d["warning"] and d["path"] == "/foot_clearance" for d in warnings)
copies = root / "copies"
job = run("generate", "--config", edited, "--format", "step,stl", "--out", copies)
assert job["diagnostics"] == warnings and job["configuration"] == rack
assert any(p["reference"] for p in job["parts"])
ids = {p["id"] for p in job["parts"] if not p["reference"]}
assert {f.name for f in (copies / "parts").iterdir()} == {
    f"{key}.{ext}" for key in ids for ext in ["step", "stl"]
}
assert run("inspect", copies / "assembly.step")["solids"] == 6  # two halves and four rings
rack["parameters"]["side_clearance"] = 20
edited.write_text(json.dumps(rack))
faults = run("validate", edited, status=1)["diagnostics"]
assert any(d["path"] == "/side_clearance" and not d["warning"] for d in faults)

target = root / "untouched"
target.mkdir()
link = root / "link"
link.symlink_to(target.resolve())
for out in [dest, link / "nested", root / "fixtures" / "nested", target / ".." / "nested"]:
    run("generate", "--config", path, "--out", out, status=1)
assert not list(target.iterdir()) and not (root / "fixtures").exists()
assert not (root / "nested").exists()

single = root / "step-only"
run("generate", "--model", name, "--out", single, "--format", "step")
assert {f.name for f in single.iterdir()} == {"assembly.step", "parts", "config.json", "manifest.json"}
assert {f.suffix for f in (single / "parts").iterdir()} == {".step"}
legacy = subprocess.check_output([bin_dir / "cad-cli", "inspect",
                                  next((single / "parts").glob("*.step")), "--json"])
assert json.loads(legacy)["solids"] == 1
print("CLI checks passed:", root)
PY
