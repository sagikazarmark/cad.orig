"""Verify physical features in checked-output.mjs downloads with an independent reader."""
from collections import Counter
from io import BytesIO
from itertools import combinations
from math import hypot, isclose, pi
from pathlib import Path
import sys
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepGProp import BRepGProp
from OCP.Bnd import Bnd_Box
from OCP.GProp import GProp_GProps
from OCP.GeomAbs import GeomAbs_Cylinder
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_FACE, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

if not __debug__:
    raise SystemExit("Run with Python assertions enabled")
root = Path(sys.argv[1])


def step(name):
    reader = STEPControl_Reader()
    reader.ReadFile(str(root / f"{name}.step"))
    assert reader.TransferRoots()
    return reader.OneShape()


def volume(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    return props.Mass()


for bore in (6.6, 7.7):
    v = volume(step(f"copy-{bore}"))
    assert isclose(v, pi * (36 - (bore / 2) ** 2) * 2, abs_tol=1e-5), v
    print(f"Washer Ø{bore}: {v:.5f} mm³")


def cylinders(shape):
    faces = TopExp_Explorer(shape, TopAbs_FACE)
    while faces.More():
        face = TopoDS.Face(faces.Current())
        surface = BRepAdaptor_Surface(face)
        if surface.GetType() == GeomAbs_Cylinder:
            cyl = surface.Cylinder()
            box = Bnd_Box()
            BRepBndLib.Add_s(face, box)
            yield tuple(round(v, 5) for v in (
                cyl.Location().X(), 2 * cyl.Radius(), box.CornerMin().Z(), box.CornerMax().Z()
            ))
        faces.Next()


for name in ("blind", "first-group", "counterbore"):
    shape = step(name)
    expected = 40 * 30 * 5 - pi * 2**2 * 4
    bores = [(0, 4, 1, 5)]
    if name == "counterbore":
        expected -= pi * (2**2 * 3 + 4**2 * 2)
        bores += [(10, 4, 0, 3), (10, 8, 3, 5)]
    assert sorted(cylinders(shape)) == bores, list(cylinders(shape))
    assert isclose(volume(shape), expected, abs_tol=1e-5), volume(shape)
    print(f"{name}: {volume(shape):.5f} mm³, cylinders (X, Ø, min Z, max Z) {bores}")

assembly = step("assembly")
it = TopExp_Explorer(assembly, TopAbs_SOLID)
solids = []
while it.More():
    solids.append(it.Current())
    it.Next()
# The fifth instance is a reference-only clearance ring.
assert len(solids) == 4, len(solids)
for a, b in combinations(solids, 2):
    common = BRepAlgoAPI_Common(a, b)
    assert common.IsDone() and abs(volume(common.Shape())) < 1e-6
print("Assembly: 4 production solids, no overlap in 6 pairs")

with ZipFile(root / "override.3mf") as archive:
    model = ET.fromstring(archive.read("3D/3dmodel.model"))
    assert len(model.findall("{*}build/{*}item")) == 2
with ZipFile(root / "coupon.zip") as archive, ZipFile(BytesIO(archive.read("plate.3mf"))) as plate:
    model = ET.fromstring(plate.read("3D/3dmodel.model"))
    head = model.find('{*}resources/{*}object[@name="head"]')
    diameters = Counter(round(2 * hypot(float(v.get("x")), float(v.get("z")) + 4.5), 4)
                        for v in head.findall(".//{*}vertex"))
    assert diameters.most_common(1)[0][0] == 3.8, diameters
print("3MF: 2 enclosure pieces; coupon bore Ø3.8 mm")
