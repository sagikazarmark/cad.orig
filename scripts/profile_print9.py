"""M9.4 XY plate: check saved Core 3MF exports from the repository root.

    python -B print.py new 80 plate.3mf
    python -B print.py through 100 native.3mf worker.3mf --repeat n2.3mf --repeat w2.3mf
    python -B print.py through 80 plate-001.3mf --prepare

Requires lib3mf and the scripts/verify1.py environment (Python 3.13, OCP).
Drawing coordinates and probe locations come from experiments/m9/fixtures.md.
"""
import argparse
import json
import math
from pathlib import Path
import sys

import lib3mf

sys.path.append(str(Path.cwd() / "scripts"))
import verify1 as v


def require(ok, message):
    if not ok:
        raise ValueError(message)


def cross(a, b):
    x, y, z = a
    u, t, w = b
    return y*w-z*t, z*u-x*w, x*t-y*u


def sub(a, b):
    return tuple(x-y for x, y in zip(a, b))


def winding(points, faces, probe):
    """Signed solid angle, in turns of 4π. No ray/diagonal tie breaking."""
    rays = [sub(p, probe) for p in points]
    lengths = [math.hypot(*p) for p in rays]
    require(min(lengths) > 0, f"probe on vertex: {probe}")
    angles = []
    for i, j, k in faces:
        a, b, c = rays[i], rays[j], rays[k]
        x, y, z = lengths[i], lengths[j], lengths[k]
        det = math.sumprod(a, cross(b, c))
        den = x*y*z + z*math.sumprod(a, b) + x*math.sumprod(b, c) + y*math.sumprod(c, a)
        angles.append(math.atan2(det, den))
    return math.fsum(angles) / math.tau


def boundary(points, faces, width, through):
    # verify1.mesh_volume has already checked connectedness and vertex links.
    # On a closed triangular surface E=3F/2; a through bore adds one handle.
    require(len(points)-len(faces)/2 == (0 if through else 2), "wrong surface genus")
    cx = width-12
    rims = {0: set(), 6: set()}
    radii = []
    for face in faces:
        a, b, c = tri = [points[i] for i in face]
        normal = cross(sub(b, a), sub(c, a))
        for axis, high in enumerate((width, 50, 6)):
            if all(abs(p[axis]) < .001 for p in tri):
                require(normal[axis] < 0, f"inverted low face {face}")
                break
            if all(abs(p[axis]-high) < .001 for p in tri):
                require(normal[axis] > 0, f"inverted high face {face}")
                break
        else:
            require(through, f"unexpected interior triangle {face}")
            # The solid's outward normal on the bore points into the void.
            require(math.sumprod(normal, (cx-a[0], 15-a[1], 0)) > 0,
                    f"inverted bore wall {face}")
            for x, y, z in tri:
                radius = math.hypot(x-cx, y-15)
                require(abs(radius-4) < .01, f"off-axis wall {(x, y, z)}")
                radii.append(radius)
                for end, angles in rims.items():
                    if abs(z-end) < .001:
                        angles.add(math.atan2(y-15, x-cx))
            for p, q in ((a, b), (b, c), (c, a)):
                r = math.hypot((p[0]+q[0])/2-cx, (p[1]+q[1])/2-15)
                require(abs(r-4) < .025, f"excessive bore chord error {face}")
    bore = None
    if through:
        for z, angles in rims.items():
            ring = sorted(angles)
            require(len(ring) >= 12, f"missing rim at z={z}")
            gaps = [b-a for a, b in zip(ring, ring[1:]+[ring[0]+math.tau])]
            require(max(gaps) < .16, f"incomplete rim at z={z}")
        bore = dict(expected_axis_xy_mm=(cx, 15), vertex_radius_range_mm=(min(radii), max(radii)),
                    rim_vertices=[len(r) for r in rims.values()])
    probes = [(cx, 15, z, not through) for z in (.1, 3, 5.9)]
    probes.extend([(width-7, 15, 3, True), (12, 15, 3, True), (cx, 35, 3, True)])
    if width == 100:
        probes.append((68, 15, 3, True))
    for x, y, z, inside in probes:
        n = winding(points, faces, (x, y, z))
        require(abs(n-int(inside)) < 1e-6, f"winding at {(x, y, z)}: {n}, expected {int(inside)}")
    return probes, bore


def check(data, wrapper, kind, width, prepare=False):
    if not __debug__:
        raise RuntimeError("verify1 requires Python assertions enabled")
    require(kind in ("new", "plain", "through") and width in (80, 100), "unsupported drawing")
    meshes, items, ids = v.package(data, wrapper)
    name = "part-001" if prepare else "root"
    require(ids == {1: name} and len(items) == 1, f"expected one {name} resource and item")
    (_, pose), = items
    points, faces = meshes[name]
    local = v.bounds(points)
    v.close(local, (0, 0, 0, width, 50, 6), .05)
    # A standalone export seats the positive-quadrant part at the origin.
    # Prepare centers one unturned copy on the default 256 mm square A1 bed.
    dx, dy = (128-width/2, 103) if prepare else (0, 0)
    v.close(pose, (*v.IDENTITY[:9], dx, dy, 0))
    placed = [v.apply(pose, p) for p in points]
    bed = v.bounds(placed)
    v.close(bed, (dx, dy, 0, dx+width, dy+50, 6), .05)
    through = kind == "through"
    exact = 6*(50*width - (16*math.pi if through else 0))
    volume = v.mesh_volume(points, faces)
    require(abs(volume/exact-1) < .002, f"volume {volume}, expected {exact} ± 0.2%")
    v.close([v.mesh_volume(placed, faces)], [volume], .01)
    probes, bore = boundary(points, faces, width, through)
    return dict(kind=kind, width_mm=width, resource=name, bounds_mm=local,
                transform=pose, print_bounds_mm=bed, vertices=len(points), triangles=len(faces),
                volume_mm3=volume, expected_mm3=exact, bore=bore, probes=probes), points


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("kind", choices=("new", "plain", "through"))
    parser.add_argument("width", type=int, choices=(80, 100))
    parser.add_argument("files", nargs="+", type=Path, help="exports of one drawing and placement")
    parser.add_argument("--prepare", action="store_true", help="single centered Prepare export (A1)")
    parser.add_argument("--repeat", action="append", default=[], type=Path, metavar="FILE",
                        help="byte-identical same-runtime replay; supply in positional file order")
    args = parser.parse_args()
    if len(args.repeat) > len(args.files):
        parser.error("more repeats than input files")
    wrapper = lib3mf.get_wrapper()
    deltas = []
    for index, path in enumerate(args.files):
        try:
            data = path.read_bytes()
            if index < len(args.repeat):
                other = args.repeat[index]
                require(data == other.read_bytes(), f"bytes differ from {other}")
            result, points = check(data, wrapper, args.kind, args.width, args.prepare)
            if not index:
                first, source = result, points
                continue
            # Native and worker may choose different diagonals or index orders.
            for key in ("vertices", "triangles"):
                require(result[key] == first[key], f"{key} differ from {args.files[0]}")
            for key in ("transform", "bounds_mm", "print_bounds_mm"):
                v.close(result[key], first[key])
            v.close([result["volume_mm3"]], [first["volume_mm3"]], .01)
            deltas.append(v.vertex_delta(points, source))
        except Exception as error:
            parser.exit(1, f"{path}: {str(error) or type(error).__name__}\n")
    first.update(lib3mf=wrapper.GetLibraryVersion(), byte_repeats=len(args.repeat),
                 max_vertex_deltas_mm=deltas)
    print(json.dumps(first, allow_nan=False, sort_keys=True))


if __name__ == "__main__":
    main()
