"""Compare portable inputs with real slicer projects in world coordinates (mm)."""
from collections import Counter
from itertools import product
import json
import math
from pathlib import Path
import re
import sys
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from profile import MACHINE
from run import CASES, INPUT, RELEASES, verify

EPS = .001
IDENTITY = "1 0 0 0 1 0 0 0 1 0 0 0"
PATH = "{http://schemas.microsoft.com/3dmanufacturing/production/2015/06}path"


def transform(points, node):
    m = list(map(float, node.get("transform", IDENTITY).split()))
    assert len(m) == 12 and all(map(math.isfinite, m))
    a,b,c,d,e,f,g,h,i=m[:9]
    det=a*(e*i-f*h)-b*(d*i-f*g)+c*(d*h-e*g)
    assert math.isfinite(det) and det>0
    return [tuple(math.sumprod((*p, 1.), m[i::3]) for i in range(3)) for p in points]


def model(z, path):
    tree = ET.fromstring(z.read(path))
    assert tree.get("unit", "millimeter") == "millimeter"
    objects = tree.findall("{*}resources/{*}object")
    by_id = {n.attrib["id"]: n for n in objects}
    assert len(by_id) == len(objects)
    return tree.findall("{*}build/{*}item"), by_id


def read(path, gui=False, bed=256):
    with ZipFile(path) as z:
        assert not any("gcode" in f.lower() for f in z.namelist())
        items, objects = model(z, "3D/3dmodel.model")
        names = {}
        if "Metadata/model_settings.config" in z.namelist():
            meta = ET.fromstring(z.read("Metadata/model_settings.config"))
            for node in meta.findall("object"):
                # Orca CLI omits the third name in the shared-instance control.
                name = node.find("metadata[@key='name']")
                names[node.attrib["id"]] = name.get("value") if name is not None else None
                assert len(node.findall("part")) == 1
                for stats in node.findall("part/mesh_stat"):
                    assert all(int(v) == 0 for k, v in stats.attrib.items()
                               if k != "face_count"), stats.attrib
            assert names.keys() == objects.keys()
        if gui:
            p = json.loads(z.read("Metadata/project_settings.config"))
            assert p["printer_settings_id"] == (MACHINE if bed==256 else "PS150") and p["nozzle_diameter"] == ["0.4"]
            assert p["printable_area"] == ["0x0", f"{bed}x0", f"{bed}x{bed}", f"0x{bed}"]
            assert float(p["printable_height"]) == 256 and p["bed_exclude_area"] == []
            assert len(meta.findall("plate")) == 1
            assigned = [n.attrib["value"] for n in
                        meta.findall("plate/model_instance/metadata[@key='object_id']")]
            assert sorted(assigned) == sorted(objects) == sorted(i.attrib["objectid"] for i in items)
        parts = []
        for item in items:
            assert item.get("printable", "1") in ("true", "1")
            oid = item.attrib["objectid"]
            obj = objects[oid]
            component = obj.findall("{*}components/{*}component")
            if component:
                # Both vendors write one external mesh per object via Production.
                c, = component
                _, meshes = model(z, c.attrib[PATH].lstrip("/"))
                mesh = meshes[c.attrib["objectid"]]
            else:
                mesh = obj
            points = [tuple(float(v.attrib[k]) for k in "xyz")
                      for v in mesh.findall("{*}mesh/{*}vertices/{*}vertex")]
            faces = [tuple(int(t.attrib[k]) for k in ("v1", "v2", "v3"))
                     for t in mesh.findall("{*}mesh/{*}triangles/{*}triangle")]
            assert points and faces and all(math.isfinite(a) for p in points for a in p)
            assert all(0 <= i < len(points) for face in faces for i in face)
            if component:
                points = transform(points, c)
            world = transform(points, item)
            assert abs(min(p[2] for p in world)) < EPS
            if gui:
                assert all(-EPS <= a <= limit + EPS for p in world for a,limit in zip(p,[bed,bed,256]))
            parts.append((names.get(oid, obj.get("name")), world, faces))
    return parts, len(objects)


def match(a, b, delta):
    # One-to-one matching even at cell boundaries. Preserve oriented triangles
    # modulo cyclic permutations and changes to vertex/triangle numbering.
    _, vs, fs = a
    _, other, triangles = b
    assert len(vs) == len(other) and len(fs) == len(triangles)
    cells = {}
    for i, p in enumerate(vs):
        cells.setdefault(tuple(math.floor(v/EPS) for v in p), set()).add(i)
    indices = []
    worst = 0.
    for p in other:
        q = tuple(u-v for u, v in zip(p, delta, strict=True))
        key = tuple(math.floor(v/EPS) for v in q)
        candidates = cells.get(key, set())
        if len(candidates) != 1 or math.dist(q, vs[next(iter(candidates))]) >= EPS:
            near = product(*(range(v-1, v+2) for v in key))
            candidates = {i for k in near for i in cells.get(k, ())}
        assert candidates, (a[0], q, delta)
        distance, idx = min((math.dist(q, vs[i]), i) for i in candidates)
        assert distance < EPS, (a[0], distance)
        worst = max(worst, distance)
        indices.append(idx)
        cells[tuple(math.floor(v/EPS) for v in vs[idx])].remove(idx)

    def oriented(a, b, c):
        return min((a, b, c), (b, c, a), (c, a, b))

    assert Counter(oriented(*t) for t in fs) == Counter(
        oriented(indices[i], indices[j], indices[k]) for i, j, k in triangles)
    return worst


def center_shift(parts,bed=256):
    points = [v for _, vs, _ in parts for v in vs]
    return [round(bed/2 - (min(axis)+max(axis))/2, 6) for axis in zip(*points)][:2] + [0.]


def scaled(before, after, target):
    """Only allow the selected object's uniform scale plus its own translation.
    Compare the entire oriented mesh; seating is checked separately by read()."""
    assert len(before) == len(after) and 0 <= target < len(before)
    rows = []
    for k, (a, b) in enumerate(zip(before, after, strict=True)):
        assert a[0] == b[0]
        factor = 1.1 if k == target else 1.
        def bounds(vs):
            return tuple(map(min, zip(*vs))), tuple(max(v)-min(v) for v in zip(*vs))
        low, dims = bounds(a[1])
        dest, size = bounds(b[1])
        assert math.dist(size, [v*factor for v in dims]) < EPS, (k, dims, size)
        delta = [y-x for x,y in zip(low,dest)]
        if k != target:
            assert math.dist(delta, [0.]*3) < EPS
        expected = [tuple(o+(x-o)*factor for x,o in zip(p,low)) for p in a[1]]
        worst = match((a[0],expected,a[2]), b, delta)
        rows.append(dict(name=b[0], before_mm=list(map(lambda x:round(x,6), dims)),
                         after_mm=[round(x,6) for x in size],
                         lower_delta_mm=[round(x,6) for x in delta], max_error_mm=round(worst,9)))
    return dict(target_item=target+1, independent=True, objects=rows)


def compare(src, path, gui, moved=False,bed=256):
    dst, count = read(path, gui,bed)
    assert len(src) == len(dst) == count, (path, len(src), len(dst), count)
    expected = center_shift(src,bed) if gui and not moved else [0., 0., 0.]
    shifts, errors = [], []
    for a, b in zip(src, dst, strict=True):
        if a[0].startswith("part-") or len({o[0] for o in src}) == len(src):
            assert a[0] == b[0], (a[0], b[0])
        delta = expected
        if moved and a[0] == "part-004":
            delta = [round(min(y)-min(x), 6) for x, y in zip(zip(*a[1]), zip(*b[1]))]
            assert -24 < delta[0] < -10 and abs(delta[1]) < 2 and abs(delta[2]) < EPS
        errors.append(match(a, b, delta))
        shifts.append(delta)
    if moved:
        assert sum(any(d) for d in shifts) == 1
    return dict(names=[p[0] for p in dst], shift_mm=shifts[3] if moved else expected,
                max_error_mm=round(max(errors), 9))


def check(result):
    hashes = {f: h for h, f in (line.split() for line in
              Path("docs/m5.5/evidence/SHA256SUMS").read_text().splitlines())}
    report = {}
    for app, (version, _, url, digest) in RELEASES.items():
        base = result / app
        release = json.loads((base / "release.json").read_text())
        assert release == dict(version=version, url=url, sha256=digest)
        report[app] = dict(release, gui_profile=MACHINE, cases={})
        gui = base / "gui"
        for case, path in CASES.items():
            verify(INPUT / path, hashes[path])
            src, count = read(INPUT / path)
            cli = base / "cli" / case
            verify(cli / "input.3mf", hashes[path])
            log = (cli / "info.txt").read_text()
            triangles = [len(t) for _, _, t in src]
            assert log.count("manifold = yes") == len(src), (case, log)
            assert list(map(int, re.findall(r"number_of_facets = (\d+)", log))) == triangles
            row = dict(input_sha256=hashes[path], input_resources=count, triangles=triangles,
                       cli=compare(src, cli / "output.3mf", False))
            for route in ("open", "add"):
                row[route] = compare(src, gui / f"{route}{case}.3mf", True)
                if case in ("distinct","shared","baked") or (case=="edited" and route=="open"):
                    before,_ = read(gui / f"{route}{case}.3mf", True)
                    after,n = read(gui / f"scale-{route}{case}.3mf", True)
                    assert n == len(src)
                    target = 3 if case == "edited" else (2 if route=="open" else 1)
                    row[route]["scale"] = scaled(before, after, target)
            if case == "edited":
                row["startup"] = compare(src, gui / "startup.3mf", True)
                before, _ = read(gui / "startup.3mf", True)
                row["drag_part_004"] = compare(before, gui / "moved.3mf", True, True)
            report[app]["cases"][case] = row
            print(app, case, "A1 GUI shift (mm)", row["open"]["shift_mm"])
    return report


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Require assertions")
    dest = Path(sys.argv[1])
    (dest / "report.json").write_text(json.dumps(check(dest), indent=2) + "\n")
