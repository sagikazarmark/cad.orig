"""Independent STEP checks of signed drawing geometry in fixtures.md."""
from math import pi, sqrt
from pathlib import Path
import sys

from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.TopAbs import TopAbs_EDGE, TopAbs_IN, TopAbs_OUT

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))
import verify1 as v

assert __debug__


def axis_at(point, direction, z):
    x, y, z0 = point
    dx, dy, dz = direction
    assert abs(dz) > .999999
    return x + (z-z0)*dx/dz, y + (z-z0)*dy/dz


def check_axes(solid, expected):
    # Check the unrounded axis at both ends. A single projected origin can
    # hide a small angular error on a long cylindrical face.
    remaining = list(expected)
    centers = []
    for face in v.shapes(solid, v.TopAbs_FACE):
        surface = v.BRepAdaptor_Surface(v.TopoDS.Face(face))
        if surface.GetType() != v.GeomAbs_Cylinder:
            continue
        cylinder = surface.Cylinder()
        axis = cylinder.Axis()
        point = axis.Location().Coord()
        direction = axis.Direction().Coord()
        matches = [row for row in remaining if abs(row[2]-cylinder.Radius()) <= 1e-4]
        assert len(matches) == 1, matches
        row, = matches
        remaining.remove(row)
        for z in row[3:]:
            xy = axis_at(point, direction, z)
            v.close(xy, row[:2], 1e-4)
            centers.append(v.rounded((*xy, z, cylinder.Radius())))
    assert not remaining
    return sorted(centers)


def read(path, kind, value):
    class StepFile:
        def read(self, name):
            assert name == path.name
            return path.read_bytes()

    solid, = v.step(StepFile(), path.name, 1)
    stats = v.measure(solid)
    planes, cylinders = v.surfaces(solid)
    probes = []

    def probe(x, y, z, inside):
        state = BRepClass3d_SolidClassifier(solid, v.gp_Pnt(x, y, z), 1e-6).State()
        assert state == (TopAbs_IN if inside else TopAbs_OUT), (path, x, y, z, inside, state)
        probes.append([x, y, z, inside])

    if kind in ("quarter", "full"):
        r = value
        low = 0 if kind == "quarter" else -10
        bounds = (low, low, 0, 10, 10, 20)
        volume = pi * (5 * 84 + 15 * (r*r - 16)) / (4 if kind == "quarter" else 1)
        axes = [(0, 0, 4, 0, 20), (0, 0, 10, 0, 5), (0, 0, r, 5, 20)]
        for radius, z, inside in [(3, 10, False), (5, 10, True), (9, 3, True),
                                  (9, 6, False), (7.5, 10, r == 8)]:
            probe(radius / sqrt(2), radius / sqrt(2), z, inside)
        probe(-4, 4, 10, kind == "full")
        probe(4, -4, 10, kind == "full")
    else:
        w = value
        bounds = (0, 0, 0, w, 50, 6)
        volume = w * 50 * 6
        axes = []
        assert kind in ("blank", "split", "cut", "fillet", "chamfer")
        if kind == "split":
            volume -= 8
            probe(1, 1, 3, False)
            probe(1, 1, 1, True)
            probe(1, 1, 5, True)
        if kind in ("cut", "fillet", "chamfer"):
            volume -= 6 * 16 * pi
            axes.append((w-12, 15, 4, 0, 6))
            for z in (.1, 3, 5.9):
                probe(w-12, 15, z, False)
            probe(w-7, 15, 3, True)
            probe(12, 15, 3, True)
            if w == 100:
                probe(68, 15, 3, True)
        rounded = kind in ("fillet", "chamfer")
        if rounded:
            volume -= 54 * (1 - pi/4)
            axes.append((3, 3, 3, 0, 6))
            probe(.25, .25, 3, False)
            probe(1, 1, 3, True)
        if kind == "chamfer":
            volume -= 12
            # The diagonal planar face spans the two intended setbacks.
            matches = [p for p in planes if p[0] > w-3 and p[1] > 47]
            assert len(matches) == 1, matches
            v.close(matches[0], (w-2, 48, 0, w, 50, 6), 1e-4)
            probe(w-.5, 49.5, 3, False)
            probe(w-1.5, 48.5, 3, True)

        # A boundary shared by two faces is visited twice. Deduplicate using
        # OCCT's located shape identity only within this imported solid.
        edges = []
        for edge in v.shapes(solid, TopAbs_EDGE):
            if not any(edge.IsSame(e) for e in edges):
                edges.append(edge)
        vertical = sorted(b for e in edges if (b := v.box(e))[:2] == b[3:5] and b[5] > b[2])
        a = [(b[2], b[5]) for b in vertical if b[:2] == (0, 0)]
        c = [(b[2], b[5]) for b in vertical if b[:2] == (w, 50)]
        assert a == ([(0, 2), (4, 6)] if kind == "split" else [] if rounded else [(0, 6)])
        assert c == ([] if kind == "chamfer" else [(0, 6)])
        if kind == "blank":
            assert len(vertical) == 4
        stats.update(vertical=vertical)
    assert set(cylinders) <= {"z"}
    actual = sorted(cylinders.get("z", []))
    assert len(actual) == len(axes), (path, actual, axes)
    for measured, expected in zip(actual, sorted(axes), strict=True):
        v.close(measured, expected, 1e-4)
    v.close(stats["bounds_mm"], bounds, 1e-4)
    assert abs(stats["volume_mm3"] - volume) <= .001, (path, stats, volume)
    assert stats["faces"] == len(planes) + len(axes)
    return dict(**stats, cylinders=actual, centers=check_axes(solid, axes),
                planes=sorted(planes), probes=probes)
