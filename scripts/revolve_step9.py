"""M9.5: independently check saved STEP exports of the stepped bushing.

    python -B revolve_step9.py 7 -270 native.step worker.step

The drawing starts on +X in the XZ plane. Positive angles turn toward +Y.
For a complete turn the final solid cannot distinguish the two sweep signs.
Only OCP and the standard library are required.
"""
import argparse
import json
import math
from pathlib import Path

from OCP.Bnd import Bnd_Box
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepCheck import BRepCheck_Analyzer, BRepCheck_NoError, BRepCheck_Shell
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepGProp import BRepGProp
from OCP.collections import Sequence_TCollection_AsciiString as Sequence
from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Cylinder, GeomAbs_Line, GeomAbs_Plane
from OCP.GProp import GProp_GProps
from OCP.gp import gp_Pnt, gp_Vec
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import (TopAbs_COMPOUND, TopAbs_COMPSOLID, TopAbs_EDGE, TopAbs_FACE,
                        TopAbs_FORWARD, TopAbs_IN, TopAbs_OUT, TopAbs_REVERSED,
                        TopAbs_SHELL, TopAbs_SOLID, TopAbs_VERTEX, TopAbs_WIRE)
from OCP.TopoDS import TopoDS, TopoDS_Iterator


MM = 0.0001
MM3 = 0.001
CLASSIFIER_TOL = 1e-6
RADII = (7, 8)
ANGLES = (-360, -270, -180, -90, 90, 180, 270, 360)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def close(label, actual, expected, tolerance=MM):
    require(all(math.isfinite(a) and abs(a-e) <= tolerance
                for a, e in zip(actual, expected, strict=True)),
            f"{label}: got {actual}, expected {expected} ± {tolerance}")


def rounded(values):
    # Normalize only the report, never a value used for acceptance.
    return tuple(round(v, 6) or 0 for v in values)


def bounds(shape):
    box = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, box, False, False)
    require(not box.IsVoid() and not box.IsOpen(), "unresolved bounds")
    return box.CornerMin().Coord() + box.CornerMax().Coord()


def children(shape, kind=None):
    it = TopoDS_Iterator(shape)
    while it.More():
        child = it.Value()
        require(kind is None or child.ShapeType() == kind,
                f"unexpected {child.ShapeType()} in {shape.ShapeType()}")
        require(child.Orientation() in (TopAbs_FORWARD, TopAbs_REVERSED),
                f"unexpected orientation of {child.ShapeType()}")
        yield child
        it.Next()


def load(path):
    reader = STEPControl_Reader()
    require(reader.ReadFile(str(path)) == IFSelect_RetDone, "STEP read failed")
    lengths = Sequence()
    reader.FileUnits(lengths, Sequence(), Sequence())
    units = [lengths.Value(i+1).ToCString() for i in range(lengths.Length())]
    require(set(units) == {"millimetre"}, f"expected millimetres, got {units}")
    require(reader.TransferRoots() == reader.NbRootsForTransfer() > 0,
            "incomplete STEP transfer")
    shape = reader.OneShape()
    require(not shape.IsNull(), "empty STEP transfer")
    while shape.ShapeType() in (TopAbs_COMPOUND, TopAbs_COMPSOLID):
        parts = list(children(shape))
        require(len(parts) == 1, "expected one solid without other geometry")
        shape = parts[0]
    require(shape.ShapeType() == TopAbs_SOLID, "expected a solid")
    return shape


def check_shell(solid):
    require(BRepCheck_Analyzer(solid, True, False, True).IsValid(), "invalid B-rep")
    shells = list(children(solid, TopAbs_SHELL))
    require(len(shells) == 1, "expected exactly one shell")
    shell = TopoDS.Shell(shells[0])
    check = BRepCheck_Shell(shell)
    require(check.Closed() == check.Orientation() == BRepCheck_NoError,
            "open or inconsistently oriented shell")
    return shell


def point(rz, degrees):
    r, z = rz
    theta = math.radians(degrees)
    return r*math.cos(theta), r*math.sin(theta), z


def extents(profile, angles):
    # Every extremum is at a profile vertex on a cardinal ray for these sweeps.
    coords = list(zip(*(point(p, a) for p in profile for a in angles)))
    return tuple(map(min, coords)) + tuple(map(max, coords))


def drawing(radius, degrees):
    """Expected face bounds, outward normals and individual boundary curves."""
    profile = [(4, 0), (10, 0), (10, 5), (radius, 5), (radius, 20), (4, 20)]
    segments = list(zip(profile, profile[1:] + profile[:1]))
    sign = 1 if degrees > 0 else -1
    rays = range(0, degrees + sign, sign*90)
    full = abs(degrees) == 360
    faces = {}
    for label, (a, b) in zip(("bottom", "flange", "shoulder", "neck", "top", "bore"),
                             segments, strict=True):
        wall = a[0] == b[0]
        if wall:
            normal = point((-1 if label == "bore" else 1, 0), degrees/2)
        else:
            normal = (0, 0, -1 if label == "bottom" else 1)
        # A full cylinder has the same axial seam twice; a full annulus
        # has two circular wires and no radial edges.
        lines = [(point(a, t), point(b, t)) for t in (0, degrees) if wall or not full]
        faces[label] = (extents((a, b), rays), normal, [a, b], lines)
    if not full:
        for label, t, sense in (("start", 0, -sign), ("end", degrees, sign)):
            normal = point((sense, 0), t+90)
            lines = [(point(a, t), point(b, t)) for a, b in segments]
            faces[label] = (extents(profile, [t]), normal, [], lines)
    return extents(profile, rays), faces


def check_trims(face, arcs, lines, degrees):
    # Match unoriented endpoints; edge traversal and parametrization may
    # differ across writers. The midpoint disambiguates opposite semicircles.
    wires = list(children(face, TopAbs_WIRE))
    require(len(wires) == (1 if lines else 2), "unexpected number of face wires")
    for wire in wires:
        for item in children(wire, TopAbs_EDGE):
            edge = TopoDS.Edge(item)
            vertices = list(children(edge, TopAbs_VERTEX))
            require(len(vertices) == 2, "expected two edge ends")
            for part in [edge, *(TopoDS.Vertex(v) for v in vertices)]:
                require(BRep_Tool.Tolerance_s(part) <= MM, "excessive trim tolerance")
            curve = BRepAdaptor_Curve(edge)
            lo, hi = curve.FirstParameter(), curve.LastParameter()
            ends = [curve.Value(t).Coord() for t in (lo, hi)]
            if curve.GetType() == GeomAbs_Line:
                match = next((pair for pair in lines if any(
                    math.dist(p, ends[0]) <= MM and math.dist(q, ends[1]) <= MM
                    for p, q in (pair, pair[::-1]))), None)
                require(match is not None, f"unexpected straight trim {ends}")
                lines.remove(match)
            else:
                require(curve.GetType() == GeomAbs_Circle, "expected circular trim")
                circle = curve.Circle()
                center = circle.Location().Coord()
                match = next(((r, z) for r, z in arcs if abs(circle.Radius()-r) <= MM
                              and math.dist(center, (0, 0, z)) <= MM), None)
                require(match is not None, f"unexpected circle {center}, R{circle.Radius()}")
                arcs.remove(match)
                r, z = match
                close("arc length", ((hi-lo)*circle.Radius(),),
                      (math.radians(abs(degrees))*r,))
                close("arc midpoint", curve.Value((lo+hi)/2).Coord(), point(match, degrees/2))
                if math.dist(ends[1], point(match, 0)) < math.dist(ends[0], point(match, 0)):
                    ends.reverse()
                close("arc start", ends[0], point(match, 0))
                close("arc end", ends[1], point(match, degrees))
    require(not arcs and not lines, f"missing trims: {arcs}, {lines}")


def check_faces(shell, expected, degrees):
    report = {}
    for shape in children(shell, TopAbs_FACE):
        face = TopoDS.Face(shape)
        require(BRep_Tool.Tolerance_s(face) <= MM, "excessive face tolerance")
        box = bounds(face)
        matches = [name for name, (target, *_) in expected.items()
                   if all(abs(a-e) <= MM for a, e in zip(box, target))]
        require(len(matches) == 1, f"unexpected face bounds: {box}")
        name = matches[0]
        _, normal, arcs, lines = expected.pop(name)
        surface = BRepAdaptor_Surface(face)
        data = dict(bounds_mm=rounded(box))
        if name in ("bore", "flange", "neck"):
            require(surface.GetType() == GeomAbs_Cylinder, f"{name}: expected cylinder")
            cylinder = surface.Cylinder()
            radius = arcs[0][0]
            close(name, (cylinder.Radius(),), (radius,))
            axis = cylinder.Axis()
            x, y, z = axis.Location().Coord()
            dx, dy, dz = axis.Direction().Coord()
            require(abs(dz) > .999999, f"{name}: expected Z axis")
            centers = []
            for height in sorted(p[1] for p in arcs):
                xy = (x + (height-z)*dx/dz, y + (height-z)*dy/dz)
                close(f"{name} axis at z={height}", xy, (0, 0))
                centers.append(rounded((*xy, height)))
            data.update(radius_mm=round(cylinder.Radius(), 6), centers_mm=centers)
        else:
            require(surface.GetType() == GeomAbs_Plane, f"{name}: expected plane")

        # Evaluate the oriented surface derivative at mid-sweep for walls.
        # Planes have constant normal even if their UV midpoint is in the bore.
        u = (surface.FirstUParameter() + surface.LastUParameter())/2
        v = (surface.FirstVParameter() + surface.LastVParameter())/2
        du, dv = gp_Vec(), gp_Vec()
        surface.D1(u, v, gp_Pnt(), du, dv)
        outward = du.Crossed(dv).Normalized()
        if face.Orientation() == TopAbs_REVERSED:
            outward.Reverse()
        close(f"{name} normal", outward.Coord(), normal, MM/10)
        check_trims(face, arcs, lines, degrees)
        report[name] = dict(**data, normal=rounded(outward.Coord()))
    require(not expected, f"missing faces: {list(expected)}")
    return report


def check_material(solid, radius, degrees):
    classifier = BRepClass3d_SolidClassifier(solid)
    classifier.PerformInfinitePoint(CLASSIFIER_TOL)
    require(classifier.State() == TopAbs_OUT, "inverted or unresolved solid")
    probes = []

    def probe(r, z, angle, inside):
        xyz = point((r, z), angle)
        classifier.Perform(gp_Pnt(*xyz), CLASSIFIER_TOL)
        want = TopAbs_IN if inside else TopAbs_OUT
        require(classifier.State() == want, f"probe {xyz}: got {classifier.State()}, want {want}")
        probes.append((*rounded(xyz), inside))

    for z in (.1, 5, 19.9):
        probe(0, z, 0, False)
    for angle in (45, 135, 225, 315):
        included = (angle if degrees > 0 else 360-angle) < abs(degrees)
        for r, z, material in ((3.9, 3, False), (3.9, 10, False), (5, 3, True),
                               (5, 10, True), (7.5, 10, radius == 8), (9, 4.9, True),
                               (9, 5.1, False), (5, -.1, False), (5, 20.1, False)):
            probe(r, z, angle, included and material)
    return probes


def read(path, radius, degrees):
    require(radius in RADII and degrees in ANGLES, "unsupported drawing")
    solid = load(path)
    shell = check_shell(solid)
    target, expected = drawing(radius, degrees)
    box = bounds(solid)
    close("bounds", box, target)
    volume = math.pi * (5*(100-16) + 15*(radius**2-16)) * abs(degrees)/360
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(solid, props, 1e-8)
    close("signed volume", (props.Mass(),), (volume,), MM3)
    faces = check_faces(shell, expected, degrees)
    probes = check_material(solid, radius, degrees)
    return dict(radius_mm=radius, signed_degrees=degrees, solids=1, shells=1,
                bounds_mm=rounded(box), volume_mm3=round(props.Mass(), 6),
                faces=faces, probes=probes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("radius", type=int, choices=RADII)
    parser.add_argument("signed_degrees", type=int, choices=ANGLES)
    parser.add_argument("files", nargs="+", type=Path)
    args = parser.parse_args()
    first = None
    for path in args.files:
        try:
            result = read(path, args.radius, args.signed_degrees)
            if first is None:
                first = result
            require(result == first, f"measurements differ from {args.files[0]}")
        except Exception as error:
            parser.exit(1, f"{path}: {error}\n")
    print(json.dumps(first, allow_nan=False, sort_keys=True))
