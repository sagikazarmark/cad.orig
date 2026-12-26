"""M9.8: read Studio and CLI exports against experiments/m9/fixtures.md.

    python -B scripts/author_read9.py DIR

Requires OCP and lib3mf. The stage names select the drawings independently
of the saved documents, producer manifests, and any reported measurements.
"""
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import sys

if not __debug__:
    raise SystemExit("Disable Python optimization: verification requires assertions")

import lib3mf
import OCP

import finish_step9 as plate
import revolve_step9 as bushing
from profile_print9 import cross, sub, winding
import verify1 as v


STAGES = {
    "plate-stock": dict(width=80, square=True, drilled=False),
    "plate-bore": dict(width=80, square=True),
    "plate-fillet": dict(width=80, fillet_only=True),
    "plate-80": dict(width=80),
    "plate-100": dict(width=100),
    "bushing-full-7": dict(radius=7, degrees=360),
    "bushing-quarter-7": dict(radius=7, degrees=90),
    "bushing-quarter-8": dict(radius=8, degrees=90),
    "bushing-full-8": dict(radius=8, degrees=360),
}
RESTORED = {f"{part}-{state}": original
            for part, original in (("plate", "plate-100"), ("bushing", "bushing-full-8"))
            for state in ("redo", "reopened")}
UNDONE = {"plate-undo": "plate-80", "bushing-undo": "bushing-quarter-8"}


def rim(points, center, radius, z, start, sweep):
    """Order the actual rim from +X (fillet: −X), allowing a periodic seam."""
    arc = []
    for i, (x, y, h) in enumerate(points):
        if abs(h-z) > .0001 or abs(math.dist((x, y), center)-radius) > .0001:
            continue
        angle = math.remainder(math.atan2(y-center[1], x-center[0])-start, math.tau)
        arc.append((0 if abs(angle) < 1e-8 else angle % math.tau, i))
    arc.sort()
    assert len(arc) >= 3, (center, radius, z)
    if sweep == math.tau:
        arc.append((arc[0][0]+sweep, arc[0][1]))
    else:
        v.close((arc[0][0], arc[-1][0]), (0, sweep), 1e-5)
    for (a, _), (b, _) in zip(arc, arc[1:]):
        assert 0 < b-a <= .12 and radius*(1-math.cos((b-a)/2)) <= .025, (a, b)
    return [i for _, i in arc]


def surfaces(points, faces, step):
    """Check each oriented triangle against a cap, radial end or wall chord.

    These drawings have vertical walls with coincident XY trims at each
    end. Require both triangles of every wall panel, allowing either
    diagonal and arbitrary triangulation within the planar caps.
    """
    owners = [set() for _ in points]
    normals, panels, segments = [], set(), {}

    def patch(indices, normal):
        key = len(normals)
        normals.append(normal)
        for i in indices:
            owners[i].add(key)
        return key

    def plane(axis, value, sign):
        patch((i for i, p in enumerate(points) if abs(p[axis]-value) <= .0001),
              tuple(sign if i == axis else 0 for i in range(3)))

    def wall(lower, upper, sign=1):
        for i, j in zip(lower, upper, strict=True):
            v.close(points[i][:2], points[j][:2], .0001)
        for a, b, c, d in zip(lower, lower[1:], upper, upper[1:]):
            dx, dy, _ = sub(points[b], points[a])
            panels.add(patch((a, b, c, d), (sign*dy, -sign*dx, 0)))

    def cylinder(name, center, radius, low, high, start=0, sweep=math.tau):
        lower, upper = [rim(points, center, radius, z, start, sweep) for z in (low, high)]
        wall(lower, upper, -1 if name == "bore" else 1)
        segments[name] = len(lower)-1

    plane(2, 0, -1)
    if "width_mm" in step:
        plane(2, 6, 1)
        w = step["width_mm"]
        r = 3 if "fillet" in step["faces"] else 0
        d = 2 if "chamfer" in step["faces"] else 0
        walls, circles, _, _ = plate.drawing(w, r, d, "bore" in step["faces"])

        def corner(xy, z):
            index, = (i for i, p in enumerate(points) if math.dist(p, (*xy, z)) <= .0001)
            return index

        for name, ends in walls.items():
            if name != "fillet":
                wall(*[[corner(p, z) for p in ends] for z in (0, 6)])
        if r:
            cylinder("fillet", *circles["fillet"], 0, 6, math.pi, math.pi/2)
        if "bore" in circles:
            cylinder("bore", *circles["bore"], 0, 6)
    else:
        plane(2, 5, 1)
        plane(2, 20, 1)
        if step["signed_degrees"] == 90:
            plane(0, 0, -1)
            plane(1, 0, -1)
        for name, r, lo, hi in (("bore", 4, 0, 20), ("flange", 10, 0, 5),
                                ("neck", step["radius_mm"], 5, 20)):
            cylinder(name, (0, 0), r, lo, hi, sweep=math.radians(step["signed_degrees"]))

    counts = Counter()
    for i, j, k in faces:
        shared = owners[i] & owners[j] & owners[k]
        assert len(shared) == 1, ("unexpected triangle", points[i], points[j], points[k])
        key, = shared
        n = cross(sub(points[j], points[i]), sub(points[k], points[i]))
        assert math.sumprod(n, normals[key]) > 0, ("inverted triangle", i, j, k)
        counts[key] += 1
    assert len(counts) == len(normals) and all(counts[k] == 2 for k in panels)
    return segments


def mesh(data, wrapper, step, prepare, part="root"):
    meshes, items, ids = v.package(data, wrapper)
    name = "part-001" if prepare else part
    assert ids == {1: name} and len(items) == 1, (ids, items)
    (_, pose), = items
    points, faces = meshes[name]
    local = v.bounds(points)
    v.close(local, step["bounds_mm"], .025)
    # The full bushing's mesh extrema need not be at the cardinal angles.
    # Prepare centers the outward-rounded footprint on the default A1 bed
    # in integer micrometres. CLI seats the mesh in the positive octant.
    if prepare:
        xy = [(256000-math.ceil((local[i+3]-local[i])*1000))//2/1000 for i in (0, 1)]
    else:
        xy = [max(0, x) for x in local[:2]]
    origin = (*xy, 0)
    v.close(pose[:9], v.IDENTITY[:9], 1e-10)
    v.close(pose[9:], sub(origin, local[:3]))
    placed = [v.apply(pose, p) for p in points]
    bed = v.bounds(placed)
    v.close(bed[:3], origin)
    assert all(-1e-5 <= x <= 256 for x in bed)
    volume = v.mesh_volume(points, faces)
    v.close([v.mesh_volume(placed, faces)], [volume], .001)
    error = volume-step["volume_mm3"]
    assert abs(error) < .002*step["volume_mm3"], (volume, step["volume_mm3"])
    closed_bore = ("bore" in step["faces"] if "width_mm" in step else step["signed_degrees"] == 360)
    assert len(points)-len(faces)/2 == (0 if closed_bore else 2)
    segments = surfaces(points, faces, step)
    for x, y, z, inside in step["probes"]:
        turns = winding(points, faces, (x, y, z))
        assert abs(turns-int(inside)) < 1e-6, ((x, y, z), turns, inside)
    return dict(resource=name, items=len(items), transform=pose, bounds_mm=local,
                print_bounds_mm=bed, vertices=len(points), triangles=len(faces),
                segments=segments, volume_mm3=volume, mesh_minus_step_mm3=error,
                probes=len(step["probes"]), sha256=sha256(data).hexdigest()), points


def compare_mesh(left, right):
    a, points = left
    b, other = right
    for field in ("vertices", "triangles", "segments"):
        assert a[field] == b[field], (field, a[field], b[field])
    v.close(a["bounds_mm"], b["bounds_mm"])
    delta = abs(a["volume_mm3"]-b["volume_mm3"])
    assert delta <= .01, delta
    return dict(max_vertex_delta_mm=v.vertex_delta(points, other), volume_delta_mm3=delta)


def stage(folder, name, wrapper, originals):
    source = RESTORED.get(name, UNDONE.get(name, name))
    drawing = STAGES[source]
    read = plate.read if "width" in drawing else bushing.read
    native = read(folder/"native/parts/root.step", **drawing)
    studio = read(folder/"studio.step", **drawing)
    # The readers independently check unrounded geometry and return
    # six-decimal measurements including oriented trims and probes.
    assert native == studio, "native and Studio STEP measurements differ"
    assert read(folder/"native/assembly.step", **drawing) == native
    step = dict(solids=native["solids"], shells=native["shells"], supports=len(native["faces"]),
                bounds_mm=native["bounds_mm"], probes=len(native["probes"]),
                native_mm3=native["volume_mm3"], studio_mm3=studio["volume_mm3"],
                volume_delta_mm3=abs(native["volume_mm3"]-studio["volume_mm3"]))
    cli = mesh((folder/"native/assembly.3mf").read_bytes(), wrapper, native, False)
    prints, deltas = {"native": cli[0]}, {}
    part = mesh((folder/"native/parts/root.3mf").read_bytes(), wrapper, native, False)
    prints["part"] = part[0]
    deltas["part"] = compare_mesh(part, cli)
    report = dict(drawing=source, step=step, prints=prints, local_mesh_deltas_vs_native=deltas)
    if source != name:
        previous, original = originals[source]
        assert studio == previous, f"STEP differs from {source}"
        deltas[source] = compare_mesh(cli, original)
    else:
        originals[name] = studio, cli
    if name in RESTORED:
        for key in ("assembly", "parts/body"):
            assert read(folder/f"snapshot/{key}.step", **drawing) == studio
            snap = mesh((folder/f"snapshot/{key}.3mf").read_bytes(), wrapper, native, False, "body")
            prints["snapshot/"+key] = snap[0]
            deltas["snapshot/"+key] = compare_mesh(snap, cli)
        first = (folder/"prepare.3mf").read_bytes()
        repeat = (folder/"repeat.3mf").read_bytes()
        matrix = json.loads((folder/"validation.json").read_bytes())["copies"][0]["matrix"]
        planned = (folder/"planned/plate-001.3mf").read_bytes()
        again = (folder/"planned-repeat/plate-001.3mf").read_bytes()
        assert planned == again
        for label, data in (("prepare", first), ("repeat", repeat), ("planned", planned), ("planned-repeat", again)):
            prepared = mesh(data, wrapper, studio, True)
            v.close(prepared[0]["transform"], matrix)
            prints[label] = prepared[0]
            deltas[label] = compare_mesh(prepared, cli)
        assert first == repeat, "repeated Prepare exports differ"
        report["byte_identical_repeats"] = True
    return report


def verify(root):
    wrapper = lib3mf.get_wrapper()
    stages, originals = {}, {}
    for name in (*STAGES, *UNDONE, *RESTORED):
        try:
            stages[name] = stage(root/name, name, wrapper, originals)
        except Exception as error:
            raise RuntimeError(f"{root/name}: {str(error) or type(error).__name__}") from error
    counts = dict(stages=len(stages), step=3*len(stages)+2*len(RESTORED),
                  three_mf=sum(len(s["prints"]) for s in stages.values()),
                  prepare_pairs=2*len(RESTORED))
    report = dict(ocp=OCP.__version__, lib3mf=wrapper.GetLibraryVersion(), counts=counts,
                  max_vertex_delta_mm=max(d["max_vertex_delta_mm"] for s in stages.values()
                                          for d in s["local_mesh_deltas_vs_native"].values()),
                  stages=stages)
    with (root/"geometry.json").open("x") as f:
        json.dump(report, f, indent=2, allow_nan=False)
    print(json.dumps(counts), "max vertex delta (mm):", report["max_vertex_delta_mm"])


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python -B scripts/author_read9.py DIR")
    verify(Path(sys.argv[1]))
