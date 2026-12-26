"""M9.7: independent OCP checks of the frozen finished plate, in mm.

    python -B scripts/finish_step9.py 80 native.step worker.step
    python -B scripts/finish_step9.py --width 100 edited.step --radius 4 --setback 2.5
    python -B scripts/finish_step9.py 80 after_A.step --fillet-only
    python -B scripts/finish_step9.py 80 baseline.step --square

The default requires BOTH finishes. The explicit intermediate stage checks
that C is still square. A final STEP cannot establish feature history.

Coplanar partitions are immaterial only on a uniquely identified outward
plane. Cancel opposite uses of the same internal edge between distinct
coplanar faces, then verify every remaining oriented boundary by its two
adjacent supports, aggregate bounds and area. Subdivisions must form one
continuous traversal of the exact analytic trim. Never merge cylindrical
faces; only the bore's actual periodic seam may cancel there. Reports are
independent of planar partitioning, edge order and bore seam placement.
"""
import argparse
from collections import defaultdict
import json
import math
from pathlib import Path

from OCP.Bnd import Bnd_Box
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.BRepCheck import BRepCheck_Analyzer, BRepCheck_NoError, BRepCheck_Shell
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepGProp import BRepGProp
from OCP.collections import (IndexedMap_TopoDS_Shape_TopTools_ShapeMapHasher as ShapeMap,
                             Sequence_TCollection_AsciiString as Sequence)
from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Cylinder, GeomAbs_Line, GeomAbs_Plane
from OCP.GProp import GProp_GProps
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt, gp_Vec
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import (TopAbs_COMPOUND, TopAbs_COMPSOLID, TopAbs_EDGE, TopAbs_FACE,
                        TopAbs_FORWARD, TopAbs_IN, TopAbs_OUT, TopAbs_REVERSED,
                        TopAbs_SHELL, TopAbs_SOLID, TopAbs_VERTEX, TopAbs_WIRE)
from OCP.TopExp import TopExp
from OCP.TopoDS import TopoDS, TopoDS_Iterator


MM = 0.0001
MM3 = 0.001
CLASSIFIER_TOL = 1e-6
WIDTHS = (80, 100)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def close(label, actual, expected, tolerance=MM):
    require(all(abs(a-e) <= tolerance for a, e in zip(actual, expected, strict=True)),
            f"{label}: got {actual}, expected {expected} ± {tolerance}")


def rounded(values):
    return tuple(round(v, 6) or 0 for v in values)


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


def unwrap(shape, kind):
    require(not shape.IsNull(), "null shape")
    while shape.ShapeType() in (TopAbs_COMPOUND, TopAbs_COMPSOLID):
        parts = list(children(shape))
        require(len(parts) == 1, "expected one object without other geometry")
        shape = parts[0]
    require(shape.ShapeType() == kind and BRepCheck_Analyzer(shape, True, False, True).IsValid(),
            f"expected one valid {kind}")
    return shape


def load(path):
    reader = STEPControl_Reader()
    require(reader.ReadFile(str(path)) == IFSelect_RetDone, "STEP read failed")
    lengths = Sequence()
    reader.FileUnits(lengths, Sequence(), Sequence())
    units = [lengths.Value(i+1).ToCString() for i in range(lengths.Length())]
    require(set(units) == {"millimetre"}, f"expected millimetres, got {units}")
    require(reader.TransferRoots() == reader.NbRootsForTransfer() > 0,
            "incomplete STEP transfer")
    solid = unwrap(reader.OneShape(), TopAbs_SOLID)
    shells = list(children(solid, TopAbs_SHELL))
    require(len(shells) == 1, "expected exactly one shell")
    shell = TopoDS.Shell(shells[0])
    check = BRepCheck_Shell(shell)
    require(check.Closed() == check.Orientation() == BRepCheck_NoError,
            "open or inconsistently oriented shell")
    return solid, shell


def bounds(shapes):
    box = Bnd_Box()
    for shape in shapes:
        BRepBndLib.AddOptimal_s(shape, box, False, False)
    require(not box.IsVoid() and not box.IsOpen(), "unresolved bounds")
    return box.CornerMin().Coord() + box.CornerMax().Coord()


def area(face):
    props = GProp_GProps()
    BRepGProp.SurfaceProperties_s(face, props, 1e-9)
    require(props.Mass() > 0, "empty face")
    return props.Mass()


def drawing(w, r, d, drilled):
    # CCW exterior, seen from above. Each vertex starts its named wall.
    starts = {"AB": (r, 0), "BC": (w, 0)}
    if d:
        starts["chamfer"] = (w, 50-d)
    starts.update(CD=(w-d, 50), DA=(0, 50))
    if r:
        starts["fillet"] = (0, r)
    names = list(starts)
    walls = {name: (starts[name], starts[nxt])
             for name, nxt in zip(names, names[1:] + names[:1])}
    circles = {"fillet": ((r, r), r)} if r else {}
    if drilled:
        circles["bore"] = ((w-12, 15), 4)
    hole = 16*math.pi if drilled else 0
    section = 50*w - hole - r*r*(1-math.pi/4) - d*d/2
    # Moments of the square minus its retained quarter disk at A and
    # the removed right triangle at C, relative to the drawing origin.
    moment_a = r**3 * (1/2 - math.pi/4 + 1/3)
    center = tuple((50*w*b - hole*h - moment_a - d*d/2*c)/section
                   for b, h, c in ((w/2, w-12, w-d/3), (25, 15, 50-d/3))) + (3,)
    return walls, circles, section, center


def normal(face, surface):
    u = (surface.FirstUParameter() + surface.LastUParameter())/2
    v = (surface.FirstVParameter() + surface.LastVParameter())/2
    point, du, dv = gp_Pnt(), gp_Vec(), gp_Vec()
    surface.D1(u, v, point, du, dv)
    n = du.Crossed(dv).Normalized()
    if face.Orientation() == TopAbs_REVERSED:
        n.Reverse()
    return point.Coord(), n.Coord()


def edges(face):
    for wire in children(face, TopAbs_WIRE):
        for item in children(wire, TopAbs_EDGE):
            edge = TopoDS.Edge(item)
            vertices = [TopoDS.Vertex(v) for v in children(edge, TopAbs_VERTEX)]
            require(len(vertices) == 2 and not BRep_Tool.Degenerated_s(edge),
                    "degenerate trim or missing vertex")
            for part in (edge, *vertices):
                require(BRep_Tool.Tolerance_s(part) <= MM, "excessive trim tolerance")
            curve = BRepAdaptor_Curve(edge)
            require(curve.GetType() in (GeomAbs_Line, GeomAbs_Circle),
                    f"nonanalytic trim: {curve.GetType()}")
            yield edge


def check_faces(shell, w, walls, circles, section):
    # Plane anchors and outward normals. Evaluate supports independently
    # of their bounds (both caps have identical projected extents).
    planes = {"bottom": ((0, 0, 0), (0, 0, -1)), "top": ((0, 0, 6), (0, 0, 1))}
    boxes = {name: (0, 0, z, w, 50, z) for name, z in (("bottom", 0), ("top", 6))}
    areas = {"bottom": section, "top": section}
    if "bore" in circles:
        areas["bore"] = 6*8*math.pi
        boxes["bore"] = (w-16, 11, 0, w-8, 19, 6)
    for name, (a, b) in walls.items():
        boxes[name] = (*map(min, a, b), 0, *map(max, a, b), 6)
        if name == "fillet":
            areas[name] = 6*math.pi*circles[name][1]/2
        else:
            length = math.dist(a, b)
            planes[name] = ((*a, 0), ((b[1]-a[1])/length, (a[0]-b[0])/length, 0))
            areas[name] = 6*length

    ids, uses, groups, report = ShapeMap(), defaultdict(list), defaultdict(list), {}
    actual_planes = {}
    for item in children(shell, TopAbs_FACE):
        face = TopoDS.Face(item)
        require(BRep_Tool.Tolerance_s(face) <= MM, "excessive face tolerance")
        surface = BRepAdaptor_Surface(face)
        point, n = normal(face, surface)
        if surface.GetType() == GeomAbs_Plane:
            plane = surface.Plane()
            matches = [key for key, (anchor, direction) in planes.items()
                       if math.dist(n, direction) <= MM/10 and plane.Distance(gp_Pnt(*anchor)) <= MM]
            require(len(matches) == 1, f"unexpected plane at {point} with normal {n}")
            name, = matches
            # Partitioning cannot license even a small step or fold.
            coefficients = (*n, math.sumprod(n, point))
            close(f"{name} coplanarity", coefficients,
                  actual_planes.setdefault(name, coefficients), 1e-8)
            report[name] = dict(normal=rounded(n))
        else:
            require(surface.GetType() == GeomAbs_Cylinder, f"unexpected surface at {point}")
            cylinder = surface.Cylinder()
            axis = cylinder.Axis()
            x, y, z = axis.Location().Coord()
            dx, dy, dz = axis.Direction().Coord()
            require(abs(dz) > .999999, "nonvertical cylinder")
            centers = [(x+(h-z)*dx/dz, y+(h-z)*dy/dz) for h in (0, 6)]
            matches = [key for key, (xy, radius) in circles.items()
                       if abs(cylinder.Radius()-radius) <= MM
                       and all(math.dist(c, xy) <= MM for c in centers)]
            require(len(matches) == 1, f"unexpected cylinder {centers}, R{cylinder.Radius()}")
            name, = matches
            require(name not in groups, f"duplicate or split cylinder: {name}")
            # Outward at A, inward into the bore, independent of seam angle.
            sign = -1 if name == "bore" else 1
            radial = gp_Vec(gp_Pnt(x, y, z), gp_Pnt(*point))
            axial = gp_Vec(dx, dy, dz)
            radial.Subtract(axial.Multiplied(axial.Dot(radial)))
            close(f"{name} normal", n, radial.Normalized().Multiplied(sign).Coord(), MM/10)
            report[name] = dict(radius_mm=round(cylinder.Radius(), 6),
                                centers_xy_mm=list(map(rounded, centers)), radial_sign=sign)
        groups[name].append(face)
        for edge in edges(face):
            uses[ids.Add(edge)].append((name, face, edge))

    require(groups.keys() == boxes.keys(), f"missing supports: {boxes.keys()-groups.keys()}")
    for name, faces in groups.items():
        box = bounds(faces)
        close(name, box, boxes[name])
        measured = math.fsum(map(area, faces))
        close(f"{name} area", (measured,), (areas[name],), MM*6)
        report[name].update(bounds_mm=rounded(box), area_mm2=round(measured, 6))

    # Record both orientations by support pair. Internal edges cancel
    # only by topological identity, never by approximate coincidence.
    boundary = defaultdict(list)
    seams = 0
    for pair in uses.values():
        require(len(pair) == 2, "nonmanifold edge")
        (a, f, e), (b, g, other) = pair
        require(e.Orientation() != other.Orientation(), "inconsistent edge traversal")
        if a != b:
            boundary[a, b].append(e)
            boundary[b, a].append(other)
        elif a == "bore":
            require(f.IsSame(g) and BRep_Tool.IsClosed_s(e, f)
                    and BRepAdaptor_Curve(e).GetType() == GeomAbs_Line, "invalid bore seam")
            seam = e if e.Orientation() == TopAbs_FORWARD else other
            p = BRep_Tool.Pnt_s(TopExp.FirstVertex_s(seam, True)).Coord()
            if p[2] > 3:
                seam = TopoDS.Edge(seam.Reversed())
            close("bore seam radius", (math.dist(p[:2], circles["bore"][0]),), (4,))
            check_run("bore seam", [seam], (*p[:2], 0), (*p[:2], 6))
            seams += 1
        else:
            require(a in planes and not f.IsSame(g), f"unexpected seam on {a}")
    require(seams == int("bore" in circles), "wrong number of bore seams")
    return report, boundary


def check_run(label, run, start, end, circle=None):
    """Consume one directed path. Only the full bore has no fixed start."""
    require(run, f"missing boundary: {label}")
    chain = [(TopExp.FirstVertex_s(e, True), TopExp.LastVertex_s(e, True), e) for e in run]
    full = start is None
    if full:
        first = chain[0][0]
        start = end = BRep_Tool.Pnt_s(first).Coord()
    else:
        roots = [a for a, _, _ in chain if not any(a.IsSame(b) for _, b, _ in chain)]
        require(len(roots) == 1, f"{label}: disconnected or closed path")
        first, = roots
    current = first
    length = 0
    if circle:
        center, radius, sense = circle
        target = radius*(math.tau if full else math.pi/2)
    else:
        target = math.dist(start, end)
        direction = gp_Vec(gp_Pnt(*start), gp_Pnt(*end)).Normalized().Coord()
    measured_start = BRep_Tool.Pnt_s(first).Coord()
    close(f"{label} start", measured_start, start)
    while chain:
        indices = [i for i, (a, _, _) in enumerate(chain) if current.IsSame(a)]
        require(len(indices) == 1, f"{label}: broken or branching path")
        a, current, edge = chain.pop(indices[0])
        curve = BRepAdaptor_Curve(edge)
        lo, hi = curve.FirstParameter(), curve.LastParameter()
        require(0 < hi-lo < math.inf, f"{label}: invalid trim range")
        sign = 1 if edge.Orientation() == TopAbs_FORWARD else -1
        for vertex, t in zip((a, current), (lo, hi) if sign > 0 else (hi, lo)):
            close(label, curve.Value(t).Coord(), BRep_Tool.Pnt_s(vertex).Coord())
        if circle:
            require(curve.GetType() == GeomAbs_Circle, f"{label}: expected circle")
            arc = curve.Circle()
            close(label, arc.Location().Coord(), center)
            close(label, (arc.Radius(),), (radius,))
            close(label, arc.Axis().Direction().Coord(), (0, 0, sign*sense), MM/10)
            length += (hi-lo)*arc.Radius()
        else:
            require(curve.GetType() == GeomAbs_Line, f"{label}: expected straight edge")
            close(label, tuple(sign*t for t in curve.Line().Direction().Coord()), direction, MM/10)
            length += hi-lo
            close(label, BRep_Tool.Pnt_s(current).Coord(),
                  tuple(x+length*t for x, t in zip(start, direction)))
    measured_end = BRep_Tool.Pnt_s(current).Coord()
    close(f"{label} end", measured_end, end)
    require(not full or current.IsSame(first), f"{label}: open bore")
    close(f"{label} length", (length,), (target,))
    return measured_start, measured_end, length


def check_outline(runs, z, sense, walls, circles, w):
    data = {}
    for name in walls | circles:
        start = end = circle = None
        if name in walls:
            a, b = walls[name][::sense]
            start, end = (*a, z), (*b, z)
        if name in circles:
            center, radius = circles[name]
            circle = ((*center, z), radius, -sense if name == "bore" else sense)
        p, q, length = check_run(f"{name} z={z}", runs.pop(name, []), start, end, circle)
        data[name] = dict(directed_length_mm=round(length*(-sense if name == "bore" else sense), 6))
        if name != "bore":
            data[name].update(start_xy=rounded(p[:2]), end_xy=rounded(q[:2]))
        if name == "chamfer":
            a, b = (p, q) if sense > 0 else (q, p)
            data[name]["setbacks_xy_mm"] = rounded((w-b[0], 50-a[1]))
    require(not runs, f"extra trims at z={z}: {list(runs)}")
    return data


def check_boundaries(boundary, walls, circles, w):
    sections = {}
    for cap, z, sense in (("bottom", 0, -1), ("top", 6, 1)):
        runs = {}
        for name in walls | circles:
            runs[name] = boundary.pop((cap, name), [])
            boundary.pop((name, cap), None)
        sections[cap] = check_outline(runs, z, sense, walls, circles, w)
    names = list(walls)
    for name, nxt in zip(names, names[1:] + names[:1]):
        corner = walls[name][1]
        check_run(f"{name}/{nxt}", boundary.pop((name, nxt), []), (*corner, 0), (*corner, 6))
        boundary.pop((nxt, name), None)
    require(not boundary, f"unexpected support adjacency: {list(boundary)}")
    return sections


def middle_section(solid, w, walls, circles, section):
    # Intersect an oriented plane patch with material to get actual face
    # wires (an unordered collection of section edges has no material side).
    plane = gp_Pln(gp_Pnt(0, 0, 3), gp_Dir(0, 0, 1))
    patch = BRepBuilderAPI_MakeFace(plane, -1., w+1., -1., 51.).Face()
    cut = BRepAlgoAPI_Common(patch, solid)
    require(cut.IsDone(), "section failed")
    face = TopoDS.Face(unwrap(cut.Shape(), TopAbs_FACE))
    require(len(list(children(face, TopAbs_WIRE))) == 1 + ("bore" in circles), "wrong wire count")
    close("section area", (area(face),), (section,), MM*6)
    runs = defaultdict(list)
    for edge in edges(face):
        curve = BRepAdaptor_Curve(edge)
        if curve.GetType() == GeomAbs_Circle:
            p = curve.Circle().Location().Coord()
            matches = [name for name, (xy, _) in circles.items() if math.dist(p, (*xy, 3)) <= MM]
        else:
            line = curve.Line()
            matches = [name for name, ends in walls.items() if name != "fillet"
                       and all(line.Distance(gp_Pnt(*p, 3)) <= MM for p in ends)]
        require(len(matches) == 1, f"ambiguous or unexpected midsection trim: {matches}")
        runs[matches[0]].append(edge)
    return check_outline(runs, 3, 1, walls, circles, w)


def check_material(solid, w, r, d, drilled):
    classifier = BRepClass3d_SolidClassifier(solid)
    classifier.PerformInfinitePoint(CLASSIFIER_TOL)
    require(classifier.State() == TopAbs_OUT, "inverted or unresolved solid")
    probes = []

    def probe(x, y, z, inside):
        classifier.Perform(gp_Pnt(x, y, z), CLASSIFIER_TOL)
        want = TopAbs_IN if inside else TopAbs_OUT
        require(classifier.State() == want, f"probe {(x, y, z)}: got {classifier.State()}, want {want}")
        probes.append((*rounded((x, y, z)), inside))

    for z in (.1, 3, 5.9):
        for x, y in ((w-7, 15), (12, 15), (w-.1, .1), (.1, 49.9)):
            probe(x, y, z, True)
        if w == 100:
            probe(68, 15, z, True)
        probe(w-12, 15, z, not drilled)
        probe(w-12+3.9, 15, z, not drilled)
        probe(w-12+4.1, 15, z, True)
        for inside, sign in ((False, -1), (True, 1)):
            if r:
                a = r*(1-1/math.sqrt(2)) + sign*min(.05, r/10)
                probe(a, a, z, inside)
            if d:
                c = d/2 + sign*min(.05, d/4)
                probe(w-c, 50-c, z, inside)
        if not d:
            probe(w-.1, 49.9, z, True)
        if not r:
            probe(.1, .1, z, True)
    for z in (-.1, 6.1):
        probe(w-7, 15, z, False)
    return probes


def read(path, width, *, radius=3, setback=2, fillet_only=False, chamfer_only=False,
         square=False, drilled=True):
    require(width in WIDTHS and 0 < radius < 50 and 0 < setback < 47-4*math.sqrt(2)
            and sum((chamfer_only, fillet_only, square)) <= 1,
            "expected width 80/100 and positive finishes clear of other corners and bore")
    d = 0 if fillet_only or square else setback
    r = 0 if chamfer_only or square else radius
    walls, circles, section, center = drawing(width, r, d, drilled)
    solid, shell = load(path)
    box = bounds([solid])
    close("bounds", box, (0, 0, 0, width, 50, 6))
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(solid, props, 1e-9, True)
    close("signed volume", (props.Mass(),), (6*section,), MM3)
    close("centroid", props.CentreOfMass().Coord(), center)
    faces, boundary = check_faces(shell, width, walls, circles, section)
    sections = check_boundaries(boundary, walls, circles, width)
    sections["middle"] = middle_section(solid, width, walls, circles, section)
    probes = check_material(solid, width, r, d, drilled)
    return dict(width_mm=width, solids=1, shells=1, bounds_mm=rounded(box),
                volume_mm3=round(props.Mass(), 6), centroid_mm=rounded(props.CentreOfMass().Coord()),
                faces=faces, sections=sections, probes=probes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--width", type=int, choices=WIDTHS, help="plate width, or pass before files")
    parser.add_argument("--radius", "--fillet", type=float, default=3., help="A radius in mm (default 3)")
    stage = parser.add_mutually_exclusive_group()
    stage.add_argument("--setback", "--chamfer", type=float, default=2., help="C setback in mm (default 2)")
    stage.add_argument("--fillet-only", action="store_true", help="explicitly expect C still square")
    stage.add_argument("--square", action="store_true", help="expect both corners square")
    parser.add_argument("--chamfer-only", action="store_true", help="explicitly expect A still square")
    parser.add_argument("--plain", action="store_true", help="expect solid stock without bore")
    parser.add_argument("files", nargs="+", type=Path)
    args = parser.parse_intermixed_args()
    if args.width is None:
        if len(args.files) < 2 or str(args.files[0]) not in ("80", "100"):
            parser.error("supply 80 or 100 before STEP files, or use --width")
        args.width = int(str(args.files.pop(0)))
    first = None
    for path in args.files:
        try:
            result = read(path, args.width, radius=args.radius, setback=args.setback,
                           fillet_only=args.fillet_only, chamfer_only=args.chamfer_only,
                           square=args.square, drilled=not args.plain)
            if first is None:
                first = result
            require(result == first, f"measurements differ from {args.files[0]}")
        except Exception as error:
            parser.exit(1, f"{path}: {error}\n")
    print(json.dumps(first, allow_nan=False, sort_keys=True))
