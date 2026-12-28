"""M8.3: CAD=... python3 scripts/verify_plates8.py WASHERS_DIR PLATES_DIR FRESH_DIR"""
import argparse
from collections import Counter
from copy import deepcopy
from io import BytesIO
import json
import math
import os
from pathlib import Path
import subprocess
from zipfile import ZipFile

import lib3mf
import verify1 as v
from verify_variants8 import cli


class Directory:
    """Use verify1's STEP reader for a standalone download."""
    def __init__(self, path):
        self.path = path

    def read(self, name):
        return (self.path / name).read_bytes()


def active(project):
    doc, = [d for d in project["documents"] if d["id"] == project["active"]]
    assert not doc["trashed"]
    return doc


def extract(path, dest):
    project = json.loads(path.read_bytes())
    doc = active(project)
    plan = doc["plan"]
    assert project["project_version"] == 2 and plan["version"] == 1
    assert plan["document"] == doc["id"] and plan["revision"] == doc["revision"]
    summary = cli("project", "extract", path, doc["id"], "--out", dest)
    assert summary == dict(valid=True, count=len(project["documents"]), project_version=2)
    assert json.loads((dest / "design.json").read_bytes()) == doc["design"]
    return project


def reconciled(before, after, edited, dest):
    old, new = active(before)["plan"], active(after)["plan"]
    assert before["id"] == after["id"] and old["document"] == new["document"]
    assert old["revision"] < new["revision"] and old["source"] != new["source"]
    originals = {c["id"]: c for c in old["copies"]}
    assert set(originals) == {c["id"] for c in new["copies"]}
    for c in new["copies"]:
        prior = originals[c["id"]]
        assert c["occurrence"] == prior["occurrence"] and c["extra"] == prior["extra"]
        if c["occurrence"] == edited:
            assert c["geometry"] != prior["geometry"]
        else:
            assert c["geometry"] == prior["geometry"] and c["id"] == prior["id"]

    # Even with current document, source and revision, the old stock cannot be approved.
    stale = deepcopy(after)
    copy = next(c for c in active(stale)["plan"]["copies"] if c["occurrence"] == edited)
    copy["geometry"] = originals[copy["id"]]["geometry"]
    path, out = dest / "stale.json", dest / "blocked"
    path.write_text(json.dumps(stale, ensure_ascii=False, allow_nan=False))
    p = subprocess.run([os.environ["CAD"], "--json", "prepare", "export", path, "--all",
                        "--out", out], capture_output=True, timeout=120)
    assert p.returncode == 1 and not p.stdout and not out.exists(), p.stderr[:500]
    error, = json.loads(p.stderr)["diagnostics"]
    assert error["code"] == "prepare" and error["message"].startswith("Stale plan:"), error


def mesh_parity(mesh, source, volume):
    # Native and WASM meshing can choose different triangle diagonals.
    points, faces = mesh
    assert len(points) == len(source[0]) and len(faces) == len(source[1])
    delta = v.vertex_delta(points, source[0])
    actual = v.mesh_volume(points, faces)
    assert math.isclose(actual, volume, rel_tol=.002), (actual, volume)
    v.close([actual], [v.mesh_volume(*source)], .01)
    return delta, actual


def grid_parts(design):
    # PS1 example: identity rotations, 42 mm pitch, 2 mm seat, 3.8 mm lip.
    # A height edit can split the definition shared by c and d.
    parts = {"plate": ("plate", (0, 0, 0), (0, 0, 0, 126, 84, 6.25))}
    recipes = []
    for item in design["parameters"]["bins"]:
        b = item["bin"]
        if b not in recipes:
            recipes.append(b)
        name = f"bin-{recipes.index(b)+1}"
        origin = (42*item["x"] + 21*b["width"], 42*item["y"] + 21*b["depth"], 2)
        x, y = 21*b["width"] - .25, 21*b["depth"] - .25
        parts[item["id"]] = name, origin, (-x, -y, 0, x, y, 7*b["height"] + 3.8)
    return parts


def grid_bundle(path, design, parts, wrapper):
    with ZipFile(path) as z:
        m = json.loads(z.read("manifest.json"))
        assert json.loads(z.read("config.json")) == m["configuration"] == design, path
        assert m["units"] == "mm" and "prototype_parts" not in m and "prototype" not in m["formats"]
        assert m["manufacturing"] == dict(quality="manufacturing", linear_mm=.025, angular_rad=.12)
        assert m["gridfinity"] == json.loads(z.read("bom.json"))
        counts = Counter(name for name, _, _ in parts.values())
        assert {b["part"]: b["quantity"] for b in m["gridfinity"]["bom"]} == dict(counts)
        defs = {d["id"]: d for d in m["parts"]}
        assert len(defs) == len(m["parts"]) and defs.keys() == counts.keys()
        meshes, items, _ = v.package(z.read("assembly.3mf"), wrapper)
        assert meshes.keys() == defs.keys()
        local = {}
        for name, d in defs.items():
            assert d["reference"] is False
            v.close(v.matrix(d["print"]), v.IDENTITY)
            solid, = v.step(z, f"parts/{name}.step", 1)
            local[name] = v.measure(solid)
            points, faces = meshes[name]
            v.close(v.bounds(points), local[name]["bounds_mm"], .03)
            assert math.isclose(v.mesh_volume(points, faces), local[name]["volume_mm3"], rel_tol=.002)
            single, build, _ = v.package(z.read(f"parts/{name}.3mf"), wrapper)
            if single != {name: meshes[name]} or len(build) != 1:
                raise AssertionError((path, name, "part differs from assembly mesh"))

        # Match actual STEP solids spatially. STEP product counters can change
        # between exports in one worker, even with identical geometry.
        remaining = [v.measure(s) for s in v.step(z, "assembly.step", 5)]
        world, poses = {}, []
        for instance, (row_name, _) in zip(m["instances"], items, strict=True):
            key = instance["id"]
            name, origin, limits = parts[key]
            assert key not in world and m["parts"][instance["part"]]["id"] == row_name == name
            pose = (*v.IDENTITY[:9], *origin)
            v.close(v.matrix(instance["pose"]), pose)
            poses.append((name, pose))
            own = local[name]
            v.close(own["bounds_mm"], limits, .001)
            center = v.apply(pose, own["centroid_mm"])
            placed = min(remaining, key=lambda s: math.dist(center, s["centroid_mm"]))
            remaining.remove(placed)
            v.close(placed["centroid_mm"], center)
            v.close(placed["bounds_mm"], [x+y for x, y in zip(limits, origin*2)], .001)
            v.close([placed["volume_mm3"]], [own["volume_mm3"]], .001)
            assert placed["faces"] == own["faces"]
            world[key] = placed
        assert world.keys() == parts.keys() and not remaining
        v.glb(z.read("assembly.glb"), meshes, poses, defs)
        row = list(v.plate(meshes, items, defs))
        v.close([row[-1][2][3]], [354])
        return meshes, dict(local=local, world=world, row=[b for _, _, b in row])


def plate_files(path, plates):
    names = {p: f"plate-{p:03}.3mf" for p in plates}
    with ZipFile(path) as z:
        assert not z.comment and sorted(z.namelist()) == sorted(names.values()), path
        return {p: z.read(name) for p, name in names.items()}


def read_plate(data, wrapper):
    with ZipFile(BytesIO(data)) as z:
        assert not z.comment and not any(i.comment for i in z.infolist())
    meshes, items, ids = v.package(data, wrapper)
    assert len(items) == len(meshes) and ids == {i: f"part-{i:03}" for i in range(1, len(items)+1)}
    return meshes, items


def check_bed(profile, boxes):
    x, y, w, h = [n/1000 for n in profile["printable"]]
    edge = profile["edge"]/1000
    seen = []
    for b in boxes:
        assert b[0] >= x+edge-1e-6 and b[1] >= y+edge-1e-6
        assert b[3] <= x+w-edge+1e-6 and b[4] <= y+h-edge+1e-6
        assert b[5] <= profile["bed"][2]/1000+1e-6
        for a in seen:
            assert any(max(b[i]-a[i+3], a[i]-b[i+3]) >= profile["gap"]/1000-1e-6 for i in (0, 1))
        for rect in profile["keepouts"]:
            u, t, width, depth = [n/1000 for n in rect]
            assert b[3] <= u+1e-6 or b[4] <= t+1e-6 or b[0] >= u+width-1e-6 or b[1] >= t+depth-1e-6
        seen.append(b)


def check_plate(plate, package, plan, report, sources, solids):
    meshes, items = package
    pending = {c["id"]: c for c in plan["copies"] if c["plate"] == plate}
    assert len(items) == len(pending)
    checked = {}
    for name, transform in items:
        points, faces = meshes[name]
        b = v.bounds(v.apply(transform, p) for p in points)
        # Anonymous 3MF resources: the seated XY minimum identifies a unique
        # copy on this plate, even when two occurrences share a definition.
        matches = [i for i, c in pending.items() if math.dist(b[:2], [n/1000 for n in c["xy"]]) < 1e-6]
        assert len(matches) == 1, (plate, name, b)
        i, = matches
        c = pending.pop(i)
        r = report[i]
        assert c["allowed"] & (1 << c["turn"])
        assert r["included"] and all(r[k] == c[k] for k in ("plate", "turn", "locked"))
        xy = [n/1000 for n in c["xy"]]
        v.close(r["xy_mm"], xy)
        v.close(b[:3], (*xy, 0), 1e-6)
        v.close(transform, r["matrix"], 1e-6)
        rotation = v.matrix(dict(rotation=[0, 0, 90*c["turn"]], translation=[0]*3))
        v.close(transform[:9], rotation[:9], 1e-9)
        part = c["definition"]
        delta, volume = mesh_parity((points, faces), sources[part], solids[part]["volume_mm3"])
        local = v.bounds(points)
        # Stock extents round out to whole micrometres.
        for dim, lo, hi in zip(r["size_mm"], local[:3], local[3:], strict=True):
            assert -1e-6 <= dim-(hi-lo) <= .001001, (i, dim, lo, hi)
        checked[i] = dict(occurrence=c["occurrence"], part=part, plate=plate, turn=c["turn"],
                          bounds_mm=b, volume_mm3=volume, triangles=len(faces), max_vertex_delta_mm=delta)
    assert not pending
    check_bed(plan["profile"], [row["bounds_mm"] for row in checked.values()])
    return checked


def prepared(base, dest, plan, definitions, sources, solids, wrapper, single):
    copies = plan["copies"]
    washer = "washer" in sources
    assert len(copies) == (6 if washer else 5)
    assert Counter(c["occurrence"] for c in copies if not c["extra"]) == Counter(definitions.keys())
    assert all(c["included"] and definitions[c["occurrence"]] == c["definition"] for c in copies)
    plates = Counter(c["plate"] for c in copies)
    assert plates.keys() <= set(plan["plates"]) and (len(plates) == 1 if washer else len(plates) > 1)
    path = base.with_suffix(".json")
    # No review, rearrangement or warning overrides: require current stock and permission.
    report = cli("prepare", "export", path, "--all", "--out", dest / "all")
    assert report["valid"] and not report["partial"] and not report["diagnostics"]
    assert report["requested"] == len(copies) and report["excluded"] == report["unplaced"] == 0
    assert report["prediction"]["status"] == "no_risk_detected"
    v.close(report["bed_mm"], [n/1000 for n in plan["profile"]["bed"]])
    assert {p["plate"]: p["quantity"] for p in report["plates"]} == {p: plates[p] for p in plan["plates"]}
    rows = {r["copy"]: r for r in report["copies"]}
    assert len(rows) == len(copies) and rows.keys() == {c["id"] for c in copies}
    assert cli("prepare", "export", path, "--all", "--out", dest / "repeat") == report
    browser = plate_files(base.with_suffix(".zip"), plates)
    native = plate_files(dest / "all/plates.zip", plates)
    repeat = plate_files(dest / "repeat/plates.zip", plates)
    assert repeat == native, "Different 3MF bytes on repeated CLI export"
    selected = read_plate(base.with_suffix(".3mf").read_bytes(), wrapper) if single else None
    matched, results = [], {}
    for plate in plates:
        web = read_plate(browser[plate], wrapper)
        replay = read_plate(native[plate], wrapper)
        if selected == web:
            assert base.with_suffix(".3mf").read_bytes() == browser[plate]
            matched.append(plate)
            out = dest / f"single-{plate}"
            one = cli("prepare", "export", path, "--plate", str(plate), "--out", out)
            assert one == dict(report, partial=len(plates) > 1)
            assert (out / f"plate-{plate:03}.3mf").read_bytes() == native[plate]
        args = plan, rows, sources, solids
        measured = check_plate(plate, web, *args)
        other = check_plate(plate, replay, *args)
        for i, row in measured.items():
            v.close(row["bounds_mm"], other[i]["bounds_mm"])
            v.close([row["volume_mm3"]], [other[i]["volume_mm3"]], .01)
        results.update(measured)
    assert results.keys() == rows.keys() and bool(matched) == single, base
    return dict(revision=plan["revision"], single_matches=matched, copies=results)


def washers(directory, root, wrapper):
    results, projects = {}, []
    for name, bore in (("original", 6.6), ("revised", 7.2)):
        base, dest = directory / name, root / name
        project = extract(base.with_suffix(".json"), dest)
        projects.append(project)
        doc = active(project)
        params = dict(outside_diameter=12, thickness=2, bore=bore)
        assert doc["design"] == dict(format_version=1, model="washer", model_version=1, parameters=params)
        ring, = v.step(Directory(directory), name + ".step", 1)
        dimensions = v.washer(params, ring)
        cli("generate", dest / "design.json", "--format", "zip", "--out", dest / "design")
        with ZipFile(dest / "design/bundle.zip") as z:
            report, _ = v.verify(z, wrapper)
            assert report["design"] == doc["design"] and report["dimensions"] == dimensions
            meshes, _, _ = v.package(z.read("assembly.3mf"), wrapper)
        points, faces = meshes["washer"]
        assert len(points)*2 == len(faces)  # closed genus-one ring
        radii = [math.hypot(x, y) for x, y, _ in points]
        v.close((min(radii), max(radii)), (bore/2, 6))
        assert any(c["turn"] for c in doc["plan"]["copies"]), "Expected a rotated washer"
        results[name] = prepared(base, dest, doc["plan"], {"washer:1": "washer"}, meshes,
                                 report["parts"], wrapper, single=True)
        results[name].update(dimensions=dimensions, step=v.measure(ring))
    reconciled(*projects, "washer:1", root)
    return results


def grids(directory, root, wrapper):
    original = json.loads(Path("examples/gridfinity-layout.json").read_bytes())
    # plates8.mjs edits c alone, leaving its former definition mate d at 3 U.
    revised = deepcopy(original)
    edited, = [b for b in revised["parameters"]["bins"] if b["id"] == "c"]
    assert edited["bin"]["height"] == 3
    edited["bin"]["height"] = 4
    results, projects = {}, []
    for name, files in (("grid", ["grid-before.zip", "grid-after.zip"]), ("revised", ["revised-design.zip"])):
        base, dest = directory / name, root / name
        project = extract(base.with_suffix(".json"), dest)
        projects.append(project)
        doc = active(project)
        design = doc["design"]
        assert design == (original if name == "grid" else revised), name
        baseplate, = [c for c in doc["plan"]["copies"] if c["occurrence"] == "plate"]
        assert baseplate["turn"] == 1 and baseplate["allowed"] == 2  # fixed at 90°
        parts = grid_parts(design)
        cli("generate", dest / "design.json", "--format", "zip", "--out", dest / "design")
        sources, native = grid_bundle(dest / "design/bundle.zip", design, parts, wrapper)
        first = None
        for file in files:
            meshes, measures = grid_bundle(directory / file, design, parts, wrapper)
            if first is not None and first != (meshes, measures):
                raise AssertionError("Grid manufacturing changed in Prepare")
            first = meshes, measures
            for key, mesh in meshes.items():
                mesh_parity(mesh, sources[key], native["local"][key]["volume_mm3"])
            for key, world in measures["world"].items():
                other = native["world"][key]
                v.close(world["bounds_mm"], other["bounds_mm"])
                v.close(world["centroid_mm"], other["centroid_mm"])
                v.close([world["volume_mm3"]], [other["volume_mm3"]], .001)
        definitions = {k: p[0] for k, p in parts.items()}
        results[name] = prepared(base, dest, doc["plan"], definitions, sources,
                                 native["local"], wrapper, single=name == "grid")
        results[name]["world"] = measures["world"]
    reconciled(*projects, edited["id"], root)
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("washers", "plates", "output"):
        parser.add_argument(name, type=Path)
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
                  washers=washers(args.washers, root / "washers", wrapper),
                  grids=grids(args.plates, root / "plates", wrapper))
    report = root / "results.json"
    report.write_text(json.dumps(result, indent=2, allow_nan=False) + "\n")
    print("M8.3 washer and Gridfinity manufacturing replay passed:", report)


if __name__ == "__main__":
    main()
