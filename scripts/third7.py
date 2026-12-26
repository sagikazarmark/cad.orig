"""M7.5: verify the disposable test-stand CLI, worker ZIP and saved fork."""
import argparse
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
from types import SimpleNamespace
from zipfile import ZipFile

import lib3mf
import verify1 as v


MODEL = "test-stand"
BOM = {"clearance": 1, "plate": 1, "spacer": 2}
BOXES = [(-36, -15, 6, 36, 15, 10), (-30, -6, 10, -18, 6, 12), (18, -6, 10, 30, 6, 12)]


def load(path):
    return json.loads(path.read_bytes())


def save(path, data):
    path.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")
    return path


def cli(*args, reject=None, text=False):
    flags = [] if text else ["--json"]
    p = subprocess.run([os.environ["CAD"], *flags, *args], capture_output=True, timeout=120)
    if reject is None:
        assert p.returncode == 0 and not p.stderr, (args, p.returncode, p.stderr[:500])
        return p.stdout.decode().removesuffix("\n") if text else json.loads(p.stdout)
    assert p.returncode == 1 and not p.stdout, (args, p.returncode, p.stderr[:500])
    error = json.loads(p.stderr)
    issue, = error["diagnostics"]
    assert error["valid"] is False and issue["warning"] is False
    assert (issue["code"], issue["path"]) == reject, error


def catalog():
    frozen = load(Path("crates/cad-documents/tests/baseline7/catalog.json"))
    rows = cli("list")
    assert len(frozen) == 10
    for row, expected in zip(rows, frozen + [
            dict(id=MODEL, version=1, name="Test stand", family="Lab")], strict=True):
        assert all(row[k] == expected[k] for k in ("id", "version", "name", "family")), row
        layout = row["id"] in ("modular-subrack", "gridfinity-layout", MODEL)
        assert row["materialize"] is row["quantities"] is layout, row
    field = cli("schema", MODEL)["properties"]["lift"]
    assert (field["type"], field["minimum"], field["maximum"]) == ("integer", 0, 20)
    mount, = [r["defaults"] for r in frozen if r["id"] == "assembly"]
    return [r["id"] for r in rows], mount


def source(root, mount):
    default = cli("defaults", MODEL)
    assert default == dict(format_version=1, model=MODEL, model_version=1, parameters={"lift": 0})
    for lift in (0, 6, 20):
        design = dict(default, parameters={"lift": lift})
        path = save(root / f"lift-{lift}.json", design)
        assert cli("validate", path) == {"valid": True, "diagnostics": []}
        expected = deepcopy(mount)
        for item in expected["instances"]:
            item["translation"][2] += lift
        assembly = cli("materialize", path)
        assert assembly == dict(format_version=1, model="assembly", model_version=2, parameters=expected)
        assert cli("quantities", path) == BOM
        fork = save(root / f"mount-{lift}.json", assembly)
        assert cli("validate", fork) == {"valid": True, "diagnostics": []}
        if lift == 0:
            # Keep the original defaults → generate → quantities exercise.
            dest = root / "default"
            cli("generate", path, "--format", "step,zip", "--out", dest)
            assert load(dest / "bom.json") == cli("quantities", path) == BOM
        if lift == 6:
            worker_case = path, design, assembly
    for bad, code, pointer in [(dict(default, parameters={"lift": 21}), "value.range", "/lift"),
                               (dict(default, model_version=2), "model.version", "/model_version")]:
        invalid = save(root / f"{code}.json", bad)
        for command in ("validate", "materialize", "quantities"):
            cli(command, invalid, reject=(code, pointer))
        cli("generate", invalid, "--out", root / code, reject=(code, pointer))
        assert not (root / code).exists()
    return worker_case


def project(path, root, design, assembly):
    assert cli("project", "validate", path)["valid"]
    saved = load(path)
    docs = [d for d in saved["documents"] if not d["trashed"]]
    stand, = [d for d in docs if d["design"] == design]
    fork, = [d for d in docs if d["design"] == assembly and d["origin"] == dict(
        kind="fork", source=stand["id"], revision=stand["revision"])]
    assert stand["id"] != fork["id"]
    # Changing the source must leave the saved snapshot at 6 mm.
    stand["design"]["parameters"]["lift"] = 20
    stand["revision"] += 1
    changed = save(root / "changed.cadproject.json", saved)
    cli("project", "extract", changed, fork["id"], "--out", root / "extracted")
    extracted = root / "extracted/design.json"
    assert load(extracted) == assembly
    return extracted


def bundle(path, design, assembly, wrapper, bom_text, native=None):
    with ZipFile(path) as z:
        assert len(z.namelist()) == len(set(z.namelist()))
        files = {name: z.read(name) for name in z.namelist()}
    m = json.loads(files["manifest.json"])
    assert json.loads(files["config.json"]) == m["configuration"] == design
    assert "prototype_parts" not in m and "prototype" not in m["formats"]
    if native is not None:
        assert native == m == load(path.parent / "manifest.json")
        assert load(path.parent / "config.json") == design
        assert sorted(p.name for p in (path.parent / "parts").iterdir()) == ["plate.step", "spacer.step"]
        loose = SimpleNamespace(read=lambda name: (path.parent / name).read_bytes())
        for solid, box in zip(v.step(loose, "assembly.step", 3), BOXES, strict=True):
            v.close(v.box(solid), box)
    if design["model"] == MODEL:
        assert m["stand"] == json.loads(files["bom.json"]) == BOM
        assert m["bom_text"] == files["bom.txt"].decode() == bom_text
        for name in ("bom.json", "bom.txt"):
            data = files.pop(name)
            if native is not None:
                assert (path.parent / name).read_bytes() == data
        # verify1 requires an assembly config, no BOM entries and identical designs
        # for comparison. Bind the original geometry and poses to the frozen mount.
        files["config.json"] = json.dumps(assembly)
        files["manifest.json"] = json.dumps(dict(m, configuration=assembly))
    else:
        assert "stand" not in m and "bom_text" not in m
    report, points = v.verify(SimpleNamespace(read=files.__getitem__, namelist=files.keys), wrapper)
    assert report["references"] == ["clearance"]
    for solid, box in zip(report["assembly"], BOXES, strict=True):
        v.close(solid["bounds_mm"], box)
    return report, points


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("browser", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not __debug__ or not Path(os.getenv("CAD", "")).is_absolute():
        parser.error("require Python assertions and an absolute CAD executable path")
    root = args.output
    root.mkdir(parents=True)
    ids, mount = catalog()
    path, design, assembly = source(root, mount)
    fork = project(args.browser / "project.cadproject.json", root, design, assembly)
    wrapper = lib3mf.get_wrapper()
    text = cli("quantities", path, text=True)
    assert text.strip()
    worker, vertices = bundle(args.browser / "stand.zip", design, assembly, wrapper, text)
    deltas = {}
    for name, config in (("native", path), ("fork", fork)):
        dest = root / name
        manifest = cli("generate", config, "--format", "step,zip", "--out", dest)
        other, points = bundle(dest / "bundle.zip", load(config), assembly, wrapper, text, manifest)
        deltas[name] = v.compare(worker, other, vertices, points)
    result = dict(catalog=ids, lift=6, stand=BOM, step=worker["assembly"], max_vertex_delta_mm=deltas,
                  ocp=v.OCP.__version__, lib3mf=wrapper.GetLibraryVersion())
    save(root / "results.json", result)
    print(json.dumps(result))


if __name__ == "__main__":
    main()
