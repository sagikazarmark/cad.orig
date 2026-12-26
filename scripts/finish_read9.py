"""Independent readback for the finished mounting plate (OCP and lib3mf)."""
import json
import math
from pathlib import Path
import sys

import lib3mf

from finish_step9 import read, drawing
from profile_print9 import cross, require, sub, winding
import verify1 as v


def mesh(path, wrapper, case):
    w, r, d, drilled = (case[k] for k in ("width", "radius", "setback", "drilled"))
    meshes, items, ids = v.package(path.read_bytes(), wrapper)
    require(ids == {1: "root"} and len(items) == 1, "expected one printable root")
    (_, pose), = items
    v.close(pose, v.IDENTITY)
    points, faces = meshes["root"]
    v.close(v.bounds(points), (0, 0, 0, w, 50, 6), .0001)
    volume = v.mesh_volume(points, faces)
    require(len(points)-len(faces)/2 == (0 if drilled else 2), "wrong surface genus")
    walls, circles, area, _ = drawing(w, r, d, drilled)
    require(abs(volume / (6*area) - 1) < .002, "volume differs from drawing")
    # Each vertical surface contributes its directed top and bottom trims.
    # Match the orthogonal planes, bevel, and oriented circular chord chains
    # independently of the ordering and triangulation within a face.
    trims = {0: {}, 6: {}}
    for tri in faces:
        a, b, c = xyz = [points[index] for index in tri]
        n = cross(sub(b, a), sub(c, a))
        require(all(p[2] in trims for p in xyz), "unexpected intermediate section")
        if a[2] == b[2] == c[2]:
            require(n[2]*(a[2]-3) > 0, "inverted cap")
            continue
        require(abs(n[2]) < .0001, "twisted wall")
        require(len({p[:2] for p in xyz}) == 2, "wall does not span a single chord")
        for u, t in zip(xyz, xyz[1:]+xyz[:1]):
            if u[2] == t[2]:
                start, end = (t[:2], u[:2]) if u[2] else (u[:2], t[:2])
                ring = trims[u[2]]
                start = tuple(start)
                require(start not in ring, "duplicate outgoing trim")
                ring[start] = tuple(end)
    require(trims[0] == trims[6], "different top and bottom contours")
    ring = trims[0]
    for name, (a, b) in walls.items():
        if name == "fillet":
            continue
        candidates = [p for p in ring if math.dist(p, a) <= .0001]
        require(len(candidates) == 1, f"missing or ambiguous {name} start")
        v.close(ring.pop(candidates[0]), b, .0001)
    segments = {}
    for name, (center, radius) in circles.items():
        arc = {p: q for p, q in ring.items() if abs(math.dist(p, center)-radius) <= .0001}
        require(len(arc) >= 3, f"missing {name}")
        segments[name] = len(arc)
        if name == "bore":
            start = end = next(iter(arc))
            turn = -math.tau
        else:
            a, end = walls[name]
            start, = (p for p in arc if math.dist(p, a) <= .0001)
            turn = math.pi/2
        p = start
        angles = []
        while p in arc:
            q = arc.pop(p)
            require(ring.pop(p) == q and abs(math.dist(q, center)-radius) <= .0001, "bad radius")
            x, y = sub((*p, 0), (*center, 0))[:2]
            u, t = sub((*q, 0), (*center, 0))[:2]
            angle = math.atan2(x*t-y*u, x*u+y*t)
            require(angle*turn > 0 and abs(angle) < .16, "inverted or coarse rim")
            require(radius*(1-math.cos(angle/2)) < .025, "excessive chord error")
            angles.append(angle)
            p = q
        require(not arc and math.dist(p, end) <= .0001, f"broken {name} chain")
        require(abs(math.fsum(angles)-turn) < .0001, "wrong angular sweep")
    require(not ring, "unrecognized boundary")
    probes = [(w-12, 15, not drilled), (w-7, 15, True),
              (.1, .1, not r), (w-.1, 49.9, not d)]
    for x, y, inside in probes:
        require(abs(winding(points, faces, (x, y, 3))-int(inside)) < 1e-6, "wrong material")
    return dict(vertices=len(points), triangles=len(faces), volume_mm3=volume,
                segments=segments, pose=pose), points


def verify(root):
    wrapper = lib3mf.get_wrapper()
    cases, editor = root/"cases", root/"editor"
    accepted = json.loads((cases/"cases.json").read_bytes())["accepted"]
    report = json.loads((editor/"finish_editor9.json").read_bytes())
    assert report["pass"] and not report["errors"]
    prints, steps, deltas = {}, {}, []
    for key, case in accepted.items():
        for i, step in enumerate(case["steps"]):
            path = (cases/step).with_suffix(".3mf")
            measured, points = mesh(path, wrapper, case)
            if i == 0:
                first, source = measured, points
            else:
                for field in ("vertices", "triangles", "segments", "pose"):
                    assert measured[field] == first[field], (key, step, field)
                assert abs(measured["volume_mm3"]-first["volume_mm3"]) <= .01
                deltas.append(v.vertex_delta(points, source))
            prints[str(path.relative_to(root))] = measured
    assert max(deltas) <= .0001
    required = {(w, 3, d) for w in (80, 100) for d in (0, 2)}
    for name, row in report["outputs"].items():
        width, r, d = (row[k] for k in ("width", "radius", "setback"))
        required.discard((width, r, d))
        measured = read(editor/row["step"], width, radius=r, setback=d or 2, fillet_only=not d)
        assert abs(measured["volume_mm3"]-row["volume_mm3"]) <= .001
        steps[name] = measured
    assert not required, required
    with (root/"geometry.json").open("x") as f:
        json.dump(dict(prints=prints, editor=steps, max_vertex_delta_mm=max(deltas)),
                  f, indent=2, allow_nan=False)
    print(len(prints), "3MF files,", len(steps), "editor STEP downloads; max vertex delta", max(deltas))


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2:
        raise SystemExit("Supply the finish-contract directory and enable assertions")
    verify(Path(sys.argv[1]))
