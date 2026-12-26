"""M8.0 synthetic CLI checks. From repo root: CAD=/path/to/cad python3 scripts/components8.py FRESH_DIR"""
import argparse
from io import BytesIO
import json
import math
import os
from pathlib import Path
import subprocess
from xml.etree import ElementTree
from zipfile import ZipFile


def save(name, value):
    path = root / f"{name}.json"
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n")
    return path


def run(*args, out=None, reject=None):
    cmd = [cad, "--json", *args]
    if out:
        cmd.extend(["--out", root / out])
    p = subprocess.run(cmd, capture_output=True, timeout=120)
    assert p.returncode == int(reject is not None), (args, p.returncode, p.stderr[:500])
    if reject is None:
        assert not p.stderr, (args, p.stderr[:500])
        return json.loads(p.stdout)
    assert not p.stdout and (not out or not os.path.lexists(root / out)), args
    code, path, message = reject
    error = json.loads(p.stderr)
    assert error == {"valid": False, "diagnostics": [
        {"code": code, "path": path, "message": message, "warning": False}
    ]}, (args, error)
    return error


def invalid(name, design, code, path, message):
    source = save(name, design)
    error = code, path, message
    cases[name] = run("validate", source, reject=error)
    run("generate", source, "--format", "step", out=name, reject=error)


def geometry(source, model, sizes, occurrences, dimensions, references=(), warnings=0, scene=None):
    name = source.stem
    design = json.loads(source.read_bytes())
    assert (design["format_version"], design["model"], design["model_version"]) == (1, model, 1)
    check = run("validate", source)
    m = run("generate", source, "--format", "step", out=name)
    assert m["configuration"] == design and m["units"] == "mm"
    assert check == {"valid": True, "diagnostics": m["diagnostics"]}
    assert [(d["code"], d["path"], d["warning"]) for d in m["diagnostics"]] == [
        ("subrack.study", "", True)] * warnings
    parts = m["parts"]
    assert [p["id"] for p in parts] == list(sizes)
    assert [i["part"] for i in m["instances"]] == occurrences
    assert tuple(i for i, p in enumerate(parts) if p["reference"]) == references
    if scene:  # The rack scene includes references omitted from the STEP export.
        assert math.dist([hi - lo for lo, hi in zip(*m["bounds"], strict=True)], scene) < 1e-5
    for part in parts:
        size = [hi - lo for lo, hi in zip(*part["bounds"], strict=True)]
        assert math.dist(size, sizes[part["id"]]) < 1e-5, (name, part["id"], size)
    built = [parts[i]["id"] for i in occurrences if i not in references]
    assert [b["part"] for b in m["export"]["build"]] == built
    step = run("inspect", root / name / "assembly.step")
    assert step["units"] == "mm" and step["solids"] == len(built)
    assert math.dist(step["dimensions"], dimensions) < 1e-5, (name, step["dimensions"])
    cases[name] = dict(model=model, version=1, parts=list(sizes), occurrences=occurrences,
                       step_solids=step["solids"], step_mm=step["dimensions"], **check)
    return step["volume_mm3"]


def defaults():
    washer = run("defaults", "washer")
    assert washer["parameters"] == dict(outside_diameter=12, bore=5.4, thickness=2)
    ring = ("washer", {"washer": (12, 12, 2)}, [0], (12, 12, 2))
    volume = geometry(save("washer", washer), *ring)
    assert math.isclose(volume, math.pi * (12**2 - 5.4**2) / 2)
    washer["parameters"]["bore"] = 11
    invalid("washer-invalid", washer, "washer.wall", "/bore", "Leave at least 1 mm of radial wall.")
    washer["parameters"]["bore"] = 6.6
    volume = geometry(save("washer-repaired", washer), *ring)
    assert math.isclose(volume, math.pi * (12**2 - 6.6**2) / 2)
    washer["parameters"]["bore"] = 10
    cases["washer-boundary"] = run("validate", save("washer-boundary", washer))
    assert cases["washer-boundary"] == {"valid": True, "diagnostics": []}

    box = run("defaults", "enclosure")
    assert box["parameters"] == dict(
        width=96, depth=64, height=32, wall=2.4, corner_radius=7, clearance=0.25, lip_depth=3,
        boss_pattern="four_corners", ventilation=True, vent_count=9, vent_width=3, vent_length=32,
        cutout=False, cutout_width=16, cutout_height=9, cutout_offset=0)
    field = run("schema", "enclosure")["properties"]["vent_count"]
    assert field["x-visible-if"] == {"ventilation": True} and field["maximum"] == 24
    enclosure = ("enclosure", {"base": (96, 64, 29.6), "lid": (96, 64, 5.4)}, [0, 1], (96, 64, 32))
    before = geometry(save("enclosure", box), *enclosure)
    box["parameters"]["vent_count"] = 24
    invalid("enclosure-invalid", box, "enclosure.vent_span", "/vent_count",
            "Use fewer or narrower slots to clear the lip and screw positions.")
    box["parameters"]["vent_count"] = 8
    after = geometry(save("enclosure-repaired", box), *enclosure)
    # One fewer rounded slot through the lid.
    assert math.isclose(after - before, 2.4 * (3 * (32 - 3) + math.pi * 1.5**2))
    box["parameters"]["clearance"] = 0.1
    cases["tight"] = run("validate", save("tight", box))
    assert cases["tight"] == {"valid": True, "diagnostics": [{
        "code": "enclosure.fit", "path": "/clearance", "warning": True,
        "message": "A tight lip may bind after printing. Check a fit sample first."}]}

    rack = run("defaults", "nuc-rackmount")
    p = rack["parameters"]
    assert (p["layout"], p["device"], p["right_device"]) == ("paired", "nuc7", "nuc8")
    p.update(layout="coupon", hold_downs=False)
    invalid("no-recess", rack, "coupon", "/hold_downs", "Enable hold-downs to test the M3 recess.")
    p["hold_downs"] = True
    geometry(save("recess", rack), "nuc-rackmount", {"coupon": (20, 16, 5)}, [0], (20, 16, 5))


def layouts():
    grid = Path("examples/gridfinity-layout.json")
    geometry(grid, "gridfinity-layout", {
        "plate": (126, 84, 6.25), "bin-1": (83.5, 41.5, 24.8),
        "bin-2": (41.5, 83.5, 24.8), "bin-3": (41.5, 41.5, 24.8)
    }, [0, 1, 2, 3, 3], (126, 84, 26.8))
    overlap = json.loads(grid.read_bytes())
    bins = overlap["parameters"]["bins"]
    assert [(b["id"], b["x"], b["y"]) for b in bins] == [
        ("a", 0, 0), ("b", 2, 0), ("c", 0, 1), ("d", 1, 1)]
    bins[3]["x"] = 0
    invalid("overlap", overlap, "gridfinity.input", "/bins/3/x", "Overlap with c at (0,1).")

    rack = Path("examples/subrack.json")
    coupon = Path("examples/subrack-coupon.json")
    field = json.loads(rack.read_bytes())["parameters"]
    assert field["coupon"] is False and field["frame"] == "Reinforced3U"
    assert json.loads(coupon.read_bytes())["parameters"] == dict(field, coupon=True)
    conflict = json.loads(rack.read_bytes())
    conflict["parameters"]["bays"][1]["slot"] = 4
    invalid("bay-conflict", conflict, "subrack.input", "/bays/1/slot",
            "Allocation overlaps another bay. Move it or repack.")
    geometry(rack, "modular-subrack", {
        "front-rail": (420, 2, 8.5), "bearing": (420, 143.3, 8.5), "upper-band": (420, 150, 4),
        "guide": (10, 148, 9.5), "deck-25mm": (24, 152, 13), "envelope-20mm": (20, 140, 110),
        "deck-30mm": (29, 152, 13), "envelope-26mm": (26, 140, 110)
    }, [0, 1, 2, 3, 4, 5, 3, 6, 7], (420, 152, 13.5),
        references=(1, 2, 5, 7), warnings=3, scene=(420, 152, 132.5))
    report = run("prepare", "arrange", rack, out="restricted")
    errors = ["#1 unplaced: Oversize restricted rack study · use Fit coupon",
              *[f"#{i} unplaced: Restricted rack study · use Fit coupon" for i in range(2, 6)],
              "No placed copies"]
    assert not report["valid"] and report["requested"] == report["unplaced"] == 5
    assert report["diagnostics"] == errors
    cases["restricted"] = run("prepare", "export", root / "restricted/project.cadproject.json",
                              "--all", out="blocked", reject=("prepare", "", "; ".join(errors)))

    geometry(coupon, "modular-subrack", {
        "key": (20, 60, 6), "slide": (20, 32, 5), "rail-gauge": (60, 2, 10), "head": (10, 3.7, 8)
    }, [0, 1, 2, 3], (90, 60, 17.5), warnings=2)
    control = run("prepare", "arrange", coupon, out="control")
    assert control["valid"] and not control["diagnostics"] and control["requested"] == 4
    assert control["unplaced"] == 0 and control["plates"] == [{"plate": 1, "quantity": 4}]
    assert run("prepare", "export", root / "control/project.cadproject.json", "--all", out="plates") == control
    with ZipFile(root / "plates/plates.zip") as archive:
        assert archive.namelist() == ["plate-001.3mf"]
        with ZipFile(BytesIO(archive.read("plate-001.3mf"))) as package:
            model = ElementTree.fromstring(package.read("3D/3dmodel.model"))
            objects = model.findall("{*}resources/{*}object")
            items = model.findall("{*}build/{*}item")
            assert len(items) == len(objects) == 4
            assert len({o.attrib["id"] for o in objects}) == 4
            assert [i.attrib["objectid"] for i in items] == [o.attrib["id"] for o in objects]
    cases["control"] = control


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    root = parser.parse_args().directory
    cad = Path(os.environ.get("CAD", "target/release/cad")).resolve(strict=True)
    if not __debug__ or root.absolute() != root.resolve() or (
            root.exists() and (not root.is_dir() or any(root.iterdir()))):
        parser.error("require assertions and a new or empty directory without symlinks or '..'")
    root.mkdir(parents=True, exist_ok=True)
    registry = sorted((m["id"], m["version"]) for m in run("list"))
    assert registry == [
        ("assembly", 2), ("enclosure", 1), ("gridfinity-baseplate", 1), ("gridfinity-bin", 1),
        ("gridfinity-layout", 1), ("modular-subrack", 1), ("nuc-gauge", 1), ("nuc-rackmount", 1),
        ("solid-part", 2), ("washer", 1)], registry
    cases = {"registry": registry}
    defaults()
    layouts()
    print("M8.0 synthetic CLI checks passed:", save("cases", cases))
