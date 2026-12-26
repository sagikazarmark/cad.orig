"""M8.2: CAD=... python3 scripts/verify_variants8.py VARIANTS_DIR FAULTS_DIR FRESH_DIR"""
import argparse
from itertools import combinations
import json
import os
from pathlib import Path
import subprocess
from zipfile import ZipFile

import lib3mf
import verify1 as v


def cli(*args):
    p = subprocess.run([os.environ["CAD"], "--json", *args], capture_output=True, timeout=120)
    assert p.returncode == 0 and not p.stderr, (args, p.returncode, p.stderr[:500])
    return json.loads(p.stdout)


def project(path):
    summary = cli("project", "validate", path)
    saved = json.loads(path.read_bytes())
    docs = saved["documents"]
    assert summary == dict(valid=True, count=len(docs), project_version=saved["project_version"])
    return docs


def grid_change(docs):
    # Keep insertion order for the order comparison; look up the edit by ID.
    layouts = [{item["id"]: item for item in d["design"]["parameters"]["bins"]}
               for d in docs if not d["trashed"] and d["design"]["model"] == "gridfinity-layout"]
    swap = {"a": "d", "d": "a"}
    for left, right in combinations(layouts, 2):
        if not swap.keys() <= left.keys() or [swap.get(k, k) for k in left] != list(right):
            continue
        heights = [bins["d"]["bin"]["height"] for bins in (left, right)]
        if heights == [3, 5]:
            expected = json.loads(json.dumps(left))
            expected["d"]["bin"]["height"] = 5
            assert expected == right
            return {"bin_order": [list(left), list(right)], "/bins/d/bin/height": heights}
    raise AssertionError("Expected a/d reorder and a height change on bin d")


def faults(directory):
    result = {"grid": grid_change(project(directory / "grid.json"))}
    original, = project(directory / "aborted.json")
    assert original["revision"] == 1 and original["design"] == cli("defaults", "enclosure")
    result["abort"] = dict(valid=True, count=1)
    for case in ("quota", "conflict"):
        docs = project(directory / f"{case}.json")
        # Project validation checks the source ID, revision and matching model.
        assert len(docs) == 2
        source, copy = docs
        assert source["design"] == cli("defaults", "enclosure") and source["revision"] == 1
        assert copy["origin"] == dict(kind="variant", source=source["id"], revision=1)
        assert copy["revision"] == 3 and copy["design"] == dict(
            source["design"], parameters=dict(source["design"]["parameters"], width=112, vent_count=8))
        result[case] = dict(valid=True, count=len(docs))
    return result


def generate(path, dest, expected, wrapper):
    assert cli("validate", path) == dict(valid=True, diagnostics=[]), path
    assert json.loads(path.read_bytes()) == expected, path
    manifest = cli("generate", path, "--format", "zip", "--out", dest)
    assert manifest["configuration"] == json.loads((dest / "config.json").read_bytes()) == expected
    with ZipFile(dest / "bundle.zip") as archive:
        assert json.loads(archive.read("manifest.json")) == manifest
        report, points = v.verify(archive, wrapper)
    assert report["design"] == expected and not report["references"]
    width = expected["parameters"]["width"]
    slots = expected["parameters"]["vent_count"]
    # verify1 checks both cylindrical ends of every slot on the STEP lid.
    assert report["dimensions"] == dict(slots=slots, paired_holes=4, lip_gap_mm=.25, cutout=False)
    placed = {s["part"]: s["bounds_mm"] for s in report["assembly"]}
    assert len(report["assembly"]) == 2 and set(placed) == {"base", "lid"}
    v.close(placed["base"], (0, 0, 0, width, 64, 29.6))
    v.close(placed["lid"], (0, 0, 26.6, width, 64, 32))
    # Independent 3MF through-hole count: for the connected, closed triangular
    # lid mesh verified above, V - F/2 = 2 - 2g. Four holes are for screws.
    lid = report["parts"]["lid"]
    assert lid["vertices"] - lid["triangles"] / 2 == 2 - 2 * (slots + 4), lid
    return report, points


def variants(directory, root, wrapper):
    path = directory / "project.json"
    docs = project(path)
    assert [d["name"] for d in docs] == ["Wide", "Standard"]
    assert all(not d["trashed"] and d["design"]["model"] == "enclosure" for d in docs)
    by_name = {d["name"]: d for d in docs}
    source, wide = by_name["Standard"], by_name["Wide"]
    assert source["id"] != wide["id"] and source["origin"] is None
    assert (source["revision"], wide["revision"]) == (1, 3)  # width, then vent count
    assert wide["origin"] == dict(kind="variant", source=source["id"], revision=source["revision"])

    standard = cli("defaults", "enclosure")
    assert standard == dict(format_version=1, model="enclosure", model_version=1, parameters=dict(
        width=96, depth=64, height=32, wall=2.4, corner_radius=7, clearance=.25, lip_depth=3,
        boss_pattern="four_corners", ventilation=True, vent_count=9, vent_width=3, vent_length=32,
        cutout=False, cutout_width=16, cutout_height=9, cutout_offset=0))
    changed = dict(standard, parameters=dict(standard["parameters"], width=112, vent_count=12))
    result = {}
    for doc, expected in ((source, standard), (wide, changed)):
        name = doc["name"].lower()
        assert doc["design"] == expected, name
        dest = root / name
        assert cli("project", "extract", path, doc["id"], "--out", dest)["valid"]
        download, vertices = generate(directory / f"{name}.json", dest / "download", expected, wrapper)
        extracted, other = generate(dest / "design.json", dest / "project", expected, wrapper)
        deltas = v.compare(download, extracted, vertices, other)
        result[name] = dict(revision=doc["revision"], dimensions=download["dimensions"],
                            assembly=download["assembly"], max_vertex_delta_mm=deltas)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("variants", type=Path)
    parser.add_argument("faults", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    root = args.output
    if not __debug__ or not os.getenv("CAD"):
        parser.error("require Python assertions and CAD pointing to the matched CLI")
    if root.absolute() != root.resolve() or "fixtures" in root.absolute().parts or (
            root.exists() and (not root.is_dir() or any(root.iterdir()))):
        parser.error("use a new or empty output directory without symlinks, fixtures or '..'")
    root.mkdir(parents=True, exist_ok=True)
    wrapper = lib3mf.get_wrapper()
    result = dict(ocp=v.OCP.__version__, lib3mf=wrapper.GetLibraryVersion(),
                  faults=faults(args.faults), variants=variants(args.variants, root, wrapper))
    report = root / "results.json"
    report.write_text(json.dumps(result, indent=2, allow_nan=False) + "\n")
    print("M8.2 variant replay and rescue backups passed:", report)


if __name__ == "__main__":
    main()
