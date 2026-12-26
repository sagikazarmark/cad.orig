"""M7.0 synthetic CLI controls. Run from the repository root with CAD set."""
import argparse
from contextlib import contextmanager
from hashlib import sha256
from io import BytesIO
import json
import math
import os
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET
from zipfile import ZipFile


examples = Path("examples")
project_file = "project.cadproject.json"
restricted = "Restricted rack study · use Fit coupon"
stale = "Stale plan: review source before arranging with --review"


def load(path):
    return json.loads(path.read_bytes())


def save(name, value):
    path = root / name
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n")
    return path


@contextmanager
def case(name):
    result = results[name] = {"status": "failed"}
    try:
        yield result
        result["status"] = "passed"
    finally:
        save("cases.json", results)
        print(f"{name}: {result['status']}", flush=True)


def run(*args, out=None, reject=None):
    cmd = [cad, "--json", *args]
    if out is not None:
        cmd.extend(["--out", root / out])
    p = subprocess.run(cmd, capture_output=True, timeout=120)
    assert p.returncode == int(reject is not None), (args, p.returncode, p.stderr[:500])
    if reject is None:
        assert not p.stderr, (args, p.stderr[:500])
        return json.loads(p.stdout) if p.stdout else None  # snapshot writes only a file
    assert not p.stdout and (out is None or not (root / out).exists()), args
    code, path, message = reject
    error = json.loads(p.stderr)
    assert error == {"valid": False, "diagnostics": [
        {"code": code, "path": path, "message": message, "warning": False}
    ]}, (args, error)
    return error


def blocked(name, source, message, *scope):
    # Even explicitly accepting slicer recentering cannot waive source errors.
    error = run("prepare", "export", source, *scope, "--accept-recentering",
                out="blocked-" + name, reject=("prepare", "", message))
    return error["diagnostics"][0]["message"]


def arrange(name, path, *args):
    report = run("prepare", "arrange", path, *args, out=name)
    project = load(root / name / project_file)
    doc, = project["documents"]
    plan = doc["plan"]
    assert project["project_version"] == 2 and plan["version"] == 1
    assert project["active"] == doc["id"] == plan["document"]
    assert plan["revision"] == doc["revision"] == 1
    assert len(plan["copies"]) == report["requested"]
    return project, plan, report


def keys(plan):
    return [[c[k] for k in ("id", "occurrence", "definition", "geometry")] for c in plan["copies"]]


def close(actual, expected, tolerance=1e-6):
    assert math.dist(actual, expected) < tolerance, (actual, expected)


def model_xml(data):
    with ZipFile(BytesIO(data)) as archive:
        assert sorted(archive.namelist()) == ["3D/3dmodel.model", "[Content_Types].xml", "_rels/.rels"]
        model = ET.fromstring(archive.read("3D/3dmodel.model"))
    assert model.attrib["unit"] == "millimeter"
    return model


def plate(data, copies, sizes):
    """Direct 3MF world bounds and transforms; full topology checks live in verify55."""
    model = model_xml(data)
    objects = {o.attrib["id"]: o for o in model.findall("{*}resources/{*}object")}
    assert len(objects) == len(model.find("{*}resources")) == len(copies)
    items = model.findall("{*}build/{*}item")
    for i, (item, c) in enumerate(zip(items, copies, strict=True), 1):
        obj = objects.pop(item.attrib["objectid"])
        assert obj.attrib["name"] == f"part-{i:03}" and obj.find(".//{*}triangle") is not None
        m = list(map(float, item.attrib["transform"].split()))
        close(m, c["matrix"])
        points = []
        for vertex in obj.findall(".//{*}vertex"):
            p = [float(vertex.attrib[k]) for k in "xyz"] + [1]
            points.append([math.sumprod(p, m[j::3]) for j in range(3)])
        x, y = c["xy_mm"]
        w, d, h = sizes[c["copy"] - 1]
        if c["turn"] % 2:
            w, d = d, w
        close(list(map(min, zip(*points))), [x, y, 0])
        close(list(map(max, zip(*points))), [x + w, y + d, h])


def assemblies():
    mount, attached, reference = (examples / f"{n}.json" for n in ("mount", "attached", "reference"))
    with case("mount-v1") as result:
        manifest = run("generate", mount, "--format", "zip", out="mount")
        design = load(mount)
        assert manifest["configuration"] == design and design["model_version"] == 1
        result["frames_error"] = run("snapshot", "frames", mount,
                                     reject=("assembly.version", "", "Expected assembly v2"))
        run("project", "pack", mount, out="pack")
        saved = load(root / "pack" / project_file)
        design["model_version"] = 2
        for instance in design["parameters"]["instances"]:
            instance["rotation"] = [0, 0, instance["rotation"]]
        assert saved["project_version"] == 1 and saved["documents"][0]["design"] == design

    with case("attached-v2") as result:
        rows = run("snapshot", "frames", attached)
        assert [r["id"] for r in rows] == ["base", "spacer-left", "spacer-right", "keepout"]
        assert [f["key"] for f in rows[0]["frames"]] == ["left_hole", "right_hole"]
        for parent, child, x in zip(rows[0]["frames"], rows[1:3], [-24, 24], strict=True):
            assert child["frames"][0]["key"] == "bottom_center"
            assert parent["world"] == child["pose"] == child["frames"][0]["world"]
            close(child["pose"]["origin_mm"], [x, 0, 4], 1e-8)
        current = run("generate", attached, "--format", "zip,stl,step", out="attached")
        assert current["instances"] == manifest["instances"]
        assert [b["part"] for b in current["export"]["build"]] == ["plate", "spacer", "spacer"]
        step = run("inspect", root / "attached/assembly.step")
        assert step["solids"] == 3
        close(step["dimensions"], [72, 30, 6], 1e-5)
        for solid, x in zip(step["measurements"][1:], [-24, 24], strict=True):
            close(solid["bounds"][0], [x - 6, -6, 4], 1e-5)
        broken = load(attached)
        broken["parameters"]["instances"][1]["attachment"]["parent_anchor"] = "missing"
        result["missing_anchor"] = run("snapshot", "frames", save("missing.json", broken), reject=(
            "assembly.anchor", "/instances/1/attachment/parent_anchor",
            'Unknown anchor "missing" on base. Restore its producer or detach spacer-left before '
            'replacing the part. Dependency: spacer-left → base.'))

    with case("reference") as result:
        preview = run("interference", reference)
        assert preview["instances"] == [{"id": "fixture-base", "part": "fixture", "reference": True},
                                        {"id": "washer-top", "part": "washer", "reference": False}]
        assert preview["pairs"] == [{"instances": [0, 1], "status": "contact"}]
        parent, child = run("snapshot", "frames", reference)
        frame, = parent["frames"]
        assert frame["key"] == "manual" and frame["world"] == child["pose"]
        close(child["pose"]["origin_mm"], [12, 24, 15], 1e-8)
        close(child["pose"]["z"], [0, -1 / math.sqrt(17), 4 / math.sqrt(17)], 1e-8)
        m = run("generate", reference, "--format", "zip,step", out="reference")
        assert m["tessellation"]["quality"] == "manufacturing"
        assert [p["reference"] for p in m["parts"]] == [True, False]
        assert [b["part"] for b in m["export"]["build"]] == ["washer"]
        step = run("inspect", root / "reference/assembly.step")
        assert step["solids"] == 1
        close([step["volume_mm3"]], [math.pi * (6**2 - 2.7**2) * 2], 1e-5)
        _, plan, report = arrange("washer", reference)
        result["keys"] = keys(plan)
        assert report["valid"] and [k[:3] for k in keys(plan)] == [[1, "washer-top", "washer"]]
        close(report["copies"][0]["matrix"][:9], [1, 0, 0, 0, 1, 0, 0, 0, 1])
        run("prepare", "export", root / "washer" / project_file, "--plate", "1", out="flat")
        flat = model_xml((root / "flat/plate-001.3mf").read_bytes())
        item, = flat.find("{*}build")
        close(list(map(float, item.attrib["transform"].split())), report["copies"][0]["matrix"])
        with ZipFile(root / "reference/bundle.zip") as z:
            manufactured = model_xml(z.read("assembly.3mf"))
            assert not any(n.startswith("parts/fixture.") for n in z.namelist())

        def mesh(model):
            obj, = model.find("{*}resources")
            vertices = sorted(tuple(round(float(v.attrib[k]), 6) for k in "xyz")
                              for v in obj.findall(".//{*}vertex"))
            triangles = len(obj.findall(".//{*}triangle"))
            assert vertices and triangles
            return vertices, triangles

        assert mesh(manufactured) == mesh(flat)
        loose = save("washer.json", run("defaults", "washer"))
        _, standalone, other = arrange("standalone", loose)
        result["fallback"] = keys(standalone)
        assert [k[:3] for k in keys(standalone)] == [[1, "washer:1", "washer"]]
        assert other["copies"] == report["copies"]

    with case("independent-copy") as result:
        part, ring = examples / "solid/plate.json", examples / "solid/ring.json"
        run("snapshot", "new", part, out="new")
        shared = load(root / "new/design.json")
        instances = shared["parameters"]["instances"]
        instances.append(dict(instances[0], id="second", translation=[110, 0, 0]))
        source = save("shared.json", shared)
        _, before, _ = arrange("pair", source)
        run("snapshot", "fork", source, "second", "other", out="fork")
        run("snapshot", "replace", root / "fork/design.json", "other", ring, out="changed")
        changed = root / "changed/design.json"
        for name, original in [("body", part), ("other", ring)]:
            run("snapshot", "extract", changed, name, out=name)
            assert load(root / name / "design.json") == load(original)
        _, after, _ = arrange("different", changed)
        first, second = keys(before)
        assert first[1:3] == ["first", "body"] and second[1:] == ["second", "body", first[3]]
        assert keys(after)[0] == first and keys(after)[1][:3] == [2, "second", "other"]
        assert keys(after)[1][3] != first[3]
        result.update(shared=keys(before), independent=keys(after))


def rack():
    field, fork, coupon = (examples / f"{n}.json" for n in ("subrack", "subrack-fork", "subrack-coupon"))
    with case("subrack") as result:
        assert run("materialize", field) == load(fork)
        bom = run("quantities", field)
        assert not bom["coupon"]
        result["quantities"] = [[r["part"], r["quantity"], r["role"]] for r in bom["bom"]]
        assert result["quantities"] == [
            ["front-rail", 1, "study"], ["bearing", 1, "reference"], ["upper-band", 1, "reference"],
            ["guide", 2, "study"], ["deck-25mm", 1, "study"], ["envelope-20mm", 1, "reference"],
            ["deck-30mm", 1, "study"], ["envelope-26mm", 1, "reference"],
            ["DIN 562 M3", 2, "purchased"], ["M3 screw", 2, "purchased"]]
        m = run("generate", field, "--format", "zip", out="study")
        assert m["subrack"] == bom and "prototype" not in m["formats"]
        assert "prototype_parts" not in m and not (root / "study/prototype.zip").exists()
        assert [b["part"] for b in m["export"]["build"]] == [
            "front-rail", "guide", "deck-25mm", "guide", "deck-30mm"]
        project, plan, report = arrange("rack", field, "--bed", "500", "500", "500")
        assert not report["valid"] and report["unplaced"] == report["requested"] == 5
        assert report["copies"][0]["size_mm"][0] == 420
        result["keys"] = keys(plan)
        assert [k[1] for k in keys(plan)] == ["rail", "a-guide", "a-deck", "b-guide", "b-deck"]
        # All parts fit and clear one another. Only the policy should fail.
        for c, xy in zip(plan["copies"], [(10, 10), (10, 50), (50, 50), (100, 50), (150, 50)], strict=True):
            c.update(plate=1, xy=[v * 1000 for v in xy])
        result["forced"] = blocked("rack", save("placed-rack.json", project),
                                   restriction_errors(5), "--all")

    with case("subrack-fork") as result:
        altered = load(fork)
        altered["parameters"]["definitions"][1]["reference"] = False
        result["unmarked"] = run("generate", save("unmarked.json", altered), out="unmarked", reject=(
            "assembly.reference", "/definitions/1/reference", "Study envelopes must remain reference only."))
        _, copied, report = arrange("rack-fork", fork)
        assert not report["valid"] and report["unplaced"] == 5
        assert keys(copied) == keys(plan) and copied["source"] != plan["source"]
        result["diagnostics"] = report["diagnostics"]
        assert result["diagnostics"] == ["#1 unplaced: Oversize restricted rack study · use Fit coupon",
                                         *[f"#{i} unplaced: {restricted}" for i in range(2, 6)],
                                         "No placed copies"]

    with case("coupon") as result:
        ids = ["key", "slide", "rail-gauge", "head"]
        layout = run("materialize", coupon)
        bom = run("quantities", coupon)
        assert bom["coupon"] and [d["id"] for d in layout["parameters"]["definitions"]] == ids
        assert [(r["part"], r["role"], r["quantity"]) for r in bom["bom"]] == [
            *((name, "printable", 1) for name in ids), ("DIN 562 M3", "purchased", 1), ("M3 screw", "purchased", 1)]
        m = run("generate", coupon, "--format", "zip", out="specimens")
        assert m["prototype_parts"] == ids and "prototype" in m["formats"] and m["subrack"] == bom
        with ZipFile(root / "specimens/prototype.zip") as z, ZipFile(root / "specimens/bundle.zip") as full:
            assert z.namelist() == ["plate.3mf", *[n + ".stl" for n in ids]]
            assert z.read("plate.3mf") == full.read("assembly.3mf")
        project, approved, report = arrange("coupon", coupon)
        assert report["valid"] and report["plates"] == [{"plate": 1, "quantity": 4}]
        assert [k[1] for k in keys(approved)] == ["key", "slide", "gauge", "head"]
        assert [k[2] for k in keys(approved)] == ids
        result["keys"] = keys(approved)
        path = root / "coupon" / project_file
        assert run("prepare", "export", path, "--plate", "1", out="print") == report
        plate((root / "print/plate-001.3mf").read_bytes(), report["copies"],
              [(20, 60, 6), (20, 32, 5), (60, 10, 2), (10, 8, 3.7)])

    with case("coupon-fork") as result:
        source = save("coupon-fork.json", layout)
        m = run("generate", source, "--format", "zip", out="unapproved")
        assert "prototype" not in m["formats"] and "prototype_parts" not in m
        assert not (root / "unapproved/prototype.zip").exists()
        clone, copied, report = arrange("unapproved-plan", source)
        assert not report["valid"] and report["unplaced"] == 4
        assert keys(copied) == keys(approved) and copied["source"] != approved["source"]
        copied["copies"] = approved["copies"]
        result["transplant"] = blocked("transplant", save("transplant.json", clone),
                                       restriction_errors(4), "--plate", "1")

    with case("invalid-exports") as result:
        together = "Keep exactly the four approved specimens together"
        result["plate"] = blocked("plate", path, "No placed copies", "--plate", "2")
        approved["copies"][-1].update(included=False, plate=None)
        result["excluded"] = blocked("excluded", save("excluded.json", project), together, "--all")
        for name, change, error in [
            ("overlap", {"xy": approved["copies"][0]["xy"]}, "Plate 1 · #1 and #4: collision or insufficient gap"),
            ("geometry", {"geometry": "a" * 64}, stale),
        ]:
            altered = load(path)
            altered["documents"][0]["plan"]["copies"][-1].update(change)
            result[name] = blocked(name, save(name + ".json", altered), error, "--plate", "1")


def restriction_errors(count):
    return "; ".join(f"Plate 1 · #{i}: {restricted}" for i in range(1, count + 1))


def grid():
    source = examples / "gridfinity-layout.json"
    with case("gridfinity") as result:
        layout = run("materialize", source)
        assert layout["model"] == "assembly" and layout["model_version"] == 2
        assert run("quantities", source) == load(examples / "gridfinity-bom.json")
        _, plan, report = arrange("small", source, "--bed", "150", "150", "256")
        saved = load(examples / "prepare-small.cadproject.json")["documents"][0]["plan"]
        assert report["valid"] and dict(plan, document=saved["document"]) == saved
        assert [d["id"] for d in layout["parameters"]["definitions"]] == ["plate", "bin-1", "bin-2", "bin-3"]
        assert [[i["id"], i["definition"]] for i in layout["parameters"]["instances"]] == [
            k[1:3] for k in keys(plan)]
        result.update(source=plan["source"], keys=keys(plan))
    sizes = [(126, 84, 6.25), (83.5, 41.5, 24.8), (41.5, 83.5, 24.8), (41.5, 41.5, 24.8), (41.5, 41.5, 24.8)]
    for name, counts in [("a1", [5]), ("small", [3, 2]), ("edited", [5])]:
        with case("prepare-" + name) as result:
            path = examples / f"prepare-{name}.cadproject.json"
            project = load(path)
            saved = project["documents"][0]["plan"]
            assert saved["source"] == plan["source"] and keys(saved) == keys(plan)
            dest = "plates-" + name
            report = run("prepare", "export", path, "--all", out=dest)
            assert report["valid"] and not report["partial"] and report["requested"] == 5
            assert report["plates"] == [{"plate": i, "quantity": n} for i, n in enumerate(counts, 1)]
            for c, original in zip(report["copies"], saved["copies"], strict=True):
                assert c["copy"] == original["id"] and c["plate"] == original["plate"]
                assert c["turn"] == original["turn"] and c["xy_mm"] == [v / 1000 for v in original["xy"]]
                x, y = [(1, 0), (0, 1), (-1, 0), (0, -1)][c["turn"]]
                close(c["matrix"][:9], [x, y, 0, -y, x, 0, 0, 0, 1])
            with ZipFile(root / dest / "plates.zip") as z:
                assert z.namelist() == [f"plate-{i:03}.3mf" for i in range(1, len(counts) + 1)]
                for i, member in enumerate(z.namelist(), 1):
                    plate(z.read(member), [c for c in report["copies"] if c["plate"] == i], sizes)
            result["copies"] = report["copies"]
    with case("stale-revision") as result:
        project = load(examples / "prepare-edited.cadproject.json")
        project["documents"][0]["revision"] += 1
        result["error"] = blocked("stale", save("stale.json", project), stale, "--all")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    root = parser.parse_args().directory
    if not __debug__ or not os.environ.get("CAD"):
        parser.error("require Python assertions and CAD pointing to a release CLI")
    cad = Path(os.environ["CAD"]).resolve(strict=True)
    if root.absolute() != root.resolve() or (root.exists() and (not root.is_dir() or any(root.iterdir()))):
        parser.error("use a new or empty directory without symlinks or '..'")
    root.mkdir(parents=True, exist_ok=True)
    inputs = ["mount", "attached", "reference", "solid/plate", "solid/ring", "subrack", "subrack-fork",
              "subrack-coupon", "gridfinity-layout", "gridfinity-bom", "prepare-a1.cadproject",
              "prepare-small.cadproject", "prepare-edited.cadproject"]
    paths = [cad, Path(__file__), *(examples / (n + ".json") for n in inputs)]
    save("inputs.json", {str(p): sha256(p.read_bytes()).hexdigest() for p in paths})
    results = {}
    assemblies()
    rack()
    grid()
