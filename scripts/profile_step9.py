"""M9.4: verify one or more saved STEP exports of the same plate drawing.

    python -B geometry.py through 100 native.step browser.step
    python -B geometry.py blind 80 plate.step --opening bottom --depth 3

Only OCP and the standard library are required. Expectations come from the
drawing and caller, never the producer's manifest or measured output.
"""
import argparse
import json
import math
from pathlib import Path

from OCP.Bnd import Bnd_Box
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepGProp import BRepGProp
from OCP.collections import Sequence_TCollection_AsciiString as Sequence
from OCP.GeomAbs import GeomAbs_Cylinder, GeomAbs_Plane
from OCP.GProp import GProp_GProps
from OCP.gp import gp_Pnt
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import (TopAbs_COMPOUND, TopAbs_COMPSOLID, TopAbs_FACE,
                        TopAbs_IN, TopAbs_OUT, TopAbs_SOLID)
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS, TopoDS_Iterator


MM = 0.0001
MM3 = 0.001
CLASSIFIER_TOL = 1e-6
KINDS = ("new", "through", "blind", "boss")
WIDTHS = (80, 100)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def close(label, actual, expected, tolerance=MM):
    require(all(math.isfinite(a) and abs(a - e) <= tolerance
                for a, e in zip(actual, expected, strict=True)),
            f"{label}: got {actual}, expected {expected} ± {tolerance}")


def rounded(values):
    # Round only the report, never inputs to an acceptance check.
    return tuple(round(v, 6) or 0 for v in values)


def bounds(shape):
    box = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, box, False, False)
    require(not box.IsVoid() and not box.IsOpen(), "unresolved bounds")
    return box.CornerMin().Coord() + box.CornerMax().Coord()


def load(path):
    reader = STEPControl_Reader()
    require(reader.ReadFile(str(path)) == IFSelect_RetDone, "STEP read failed")
    lengths = Sequence()
    reader.FileUnits(lengths, Sequence(), Sequence())
    units = [lengths.Value(i + 1).ToCString() for i in range(lengths.Length())]
    require(set(units) == {"millimetre"}, f"expected millimetres, got {units}")
    require(reader.TransferRoots() == reader.NbRootsForTransfer() > 0,
            "incomplete STEP transfer")
    shape = reader.OneShape()
    require(not shape.IsNull() and BRepCheck_Analyzer(shape).IsValid(), "invalid shape")
    # Permit packaging, but never silently ignore a second body or loose geometry.
    while shape.ShapeType() in (TopAbs_COMPOUND, TopAbs_COMPSOLID):
        children = TopoDS_Iterator(shape)
        require(children.More(), "empty compound")
        shape = children.Value()
        children.Next()
        require(not children.More(), "expected one solid without other geometry")
    require(shape.ShapeType() == TopAbs_SOLID, "expected a solid")
    return shape


def check_cylinder(surface, box, x, lo, hi):
    cylinder = surface.Cylinder()
    axis = cylinder.Axis()
    px, py, pz = axis.Location().Coord()
    dx, dy, dz = axis.Direction().Coord()
    require(abs(dz) > .999999, "cylinder is not axial to Z")
    close("radius", (cylinder.Radius(),), (4,))
    close("cylindrical wall", box, (x-4, 11, lo, x+4, 19, hi))
    # Either parametrization of the axis is legitimate. Evaluate it at both
    # ends to catch a tilted tool with a correct center only at the start.
    centers = []
    for z in (lo, hi):
        xy = (px + (z-pz)*dx/dz, py + (z-pz)*dy/dz)
        close(f"axis at z={z}", xy, (x, 15))
        centers.append(rounded((*xy, z)))
    return dict(centers_mm=centers, radius_mm=round(cylinder.Radius(), 6),
                bounds_mm=rounded(box))


def check_faces(solid, w, kind, lo, hi, cap):
    x = w - 12
    expected = [(0, 0, 0, w, 50, 0), (0, 0, 6, w, 50, 6),
                (0, 0, 0, 0, 50, 6), (w, 0, 0, w, 50, 6),
                (0, 0, 0, w, 0, 6), (0, 50, 0, w, 50, 6)]
    if cap is not None:
        expected.append((x-4, 11, cap, x+4, 19, cap))
    planes, cylinders = [], []
    faces = TopExp_Explorer(solid, TopAbs_FACE)
    while faces.More():
        face = TopoDS.Face(faces.Current())
        surface = BRepAdaptor_Surface(face)
        box = bounds(face)
        if surface.GetType() == GeomAbs_Plane:
            planes.append(box)
        elif surface.GetType() == GeomAbs_Cylinder and kind != "new":
            cylinders.append(check_cylinder(surface, box, x, lo, hi))
        else:
            raise ValueError(f"unexpected surface {surface.GetType()} at {box}")
        faces.Next()
    require(len(cylinders) == int(kind != "new"), f"unexpected cylinders: {cylinders}")
    # Fusing a cylinder starting at z=0 can leave its coplanar bottom disk.
    if kind == "boss" and len(planes) == len(expected) + 1:
        expected.append((x-4, 11, 0, x+4, 19, 0))
    for box in planes:
        matches = [p for p in expected if all(abs(a-e) <= MM for a, e in zip(box, p))]
        require(len(matches) == 1, f"unexpected planar face: {box}")
        expected.remove(matches[0])
    require(not expected, f"missing planar faces: {expected}")
    return sorted(map(rounded, planes)), cylinders


def check_material(solid, w, kind, lo, hi):
    classifier = BRepClass3d_SolidClassifier(solid)
    classifier.PerformInfinitePoint(CLASSIFIER_TOL)
    require(classifier.State() == TopAbs_OUT, "inverted or unresolved solid")
    probes = []

    def probe(x, y, z, inside):
        classifier.Perform(gp_Pnt(x, y, z), CLASSIFIER_TOL)
        want = TopAbs_IN if inside else TopAbs_OUT
        require(classifier.State() == want,
                f"probe {(x, y, z)}: got {classifier.State()}, expected {want}")
        probes.append((*rounded((x, y, z)), inside))

    x = w - 12
    for z in (.1, 3, 5.9):
        if kind != "blind" or min(abs(z-lo), abs(z-hi)) > MM:
            probe(x, 15, z, not (lo < z < hi))
    if kind == "blind":
        probe(x, 15, (lo+hi)/2, False)
        probe(x, 15, (hi+6)/2 if lo == 0 else lo/2, True)
    probe(x, 15, -.1, False)
    probe(x, 15, 7.5, kind == "boss")
    probe(x, 15, 9.1, False)
    for px, py in [(w-7, 15), (12, 15), (x, 35)] + ([(68, 15)] if w == 100 else []):
        probe(px, py, 3, True)
        probe(px, py, 7.5, False)
    return probes


def read(path, kind, width, *, depth=None, opening=None):
    """Return a path-independent, six-decimal measurement for parity checks."""
    require(kind in KINDS and width in WIDTHS, "unsupported drawing")
    lo, hi, cap = 0, 0, None
    if kind == "blind":
        depth = 3 if depth is None else depth
        opening = "bottom" if opening is None else opening
        require(opening in ("bottom", "top") and 0 < depth < 6,
                "expected blind opening bottom/top and depth strictly between 0 and 6")
        if opening == "bottom":
            lo, hi, cap = 0, depth, depth
        else:
            lo, hi, cap = 6-depth, 6, 6-depth
    else:
        require(depth is None and opening is None, "only blind takes depth and opening")
        if kind == "through":
            hi = 6
        elif kind == "boss":
            lo, hi, cap = 6, 9, 9

    solid = load(path)
    box = bounds(solid)
    close("bounds", box, (0, 0, 0, width, 50, 9 if kind == "boss" else 6))
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(solid, props, 1e-8)
    base = width * 50 * 6
    delta = (hi-lo) * 16 * math.pi * (1 if kind == "boss" else -1)
    volume = base + delta
    close("signed volume", (props.Mass(),), (volume,), MM3)
    center = props.CentreOfMass().Coord()
    expected = tuple((base*a + delta*b)/volume for a, b in
                     zip((width/2, 25, 3), (width-12, 15, (lo+hi)/2)))
    close("centroid", center, expected)
    planes, cylinders = check_faces(solid, width, kind, lo, hi, cap)
    probes = check_material(solid, width, kind, lo, hi)
    return dict(kind=kind, width_mm=width, solids=1, bounds_mm=rounded(box),
                volume_mm3=round(props.Mass(), 6), centroid_mm=rounded(center),
                planes_mm=planes, cylinders=cylinders, probes=probes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=KINDS)
    parser.add_argument("width", type=int, choices=WIDTHS)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--depth", type=float, help="blind depth in mm (default 3)")
    parser.add_argument("--opening", choices=("bottom", "top"),
                        help="blind mouth at z=0 (bottom, default) or z=6 (top)")
    args = parser.parse_args()
    first = None
    for path in args.files:
        try:
            result = read(path, args.kind, args.width, depth=args.depth, opening=args.opening)
            if first is None:
                first = result
            require(result == first, f"measurements differ from {args.files[0]}")
        except Exception as error:
            parser.exit(1, f"{path}: {error}\n")
    print(json.dumps(first, allow_nan=False, sort_keys=True))
