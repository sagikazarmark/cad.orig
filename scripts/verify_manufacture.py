"""Check manufacture-ui.mjs downloads with OpenCascade and the 3MF build XML."""
from collections import Counter
from math import hypot, isclose, pi
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
import zipfile

from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepGProp import BRepGProp
from OCP.Bnd import Bnd_Box
from OCP.GProp import GProp_GProps
from OCP.GeomAbs import GeomAbs_Cylinder
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

if not __debug__:
    raise SystemExit("Run with Python assertions enabled")
root = Path(sys.argv[1])
reader = STEPControl_Reader()
reader.ReadFile(str(root / "taller.step"))
assert reader.TransferRoots()
shape = reader.OneShape()
properties = GProp_GProps()
BRepGProp.VolumeProperties_s(shape, properties)
assert isclose(properties.Mass(), 40 * 30 * 10 - 2 * pi * 2**2 * 10, abs_tol=1e-5)
faces = TopExp_Explorer(shape, TopAbs_FACE)
centers = []
while faces.More():
    face = TopoDS.Face(faces.Current())
    surface = BRepAdaptor_Surface(face)
    if surface.GetType() == GeomAbs_Cylinder:
        cylinder = surface.Cylinder()
        assert isclose(cylinder.Radius(), 2)
        box = Bnd_Box()
        BRepBndLib.Add_s(face, box)
        assert abs(box.CornerMin().Z()) < 1e-5
        assert abs(box.CornerMax().Z() - 10) < 1e-5
        centers.append(round(cylinder.Location().X(), 5))
    faces.Next()
assert sorted(centers) == [0, 10], centers
print("STEP: two Ø4 × 10 mm shafts;", properties.Mass(), "mm³")

for name, count in [("one", 1), ("six", 6), ("sets", 4)]:
    with zipfile.ZipFile(root / f"{name}.3mf") as archive:
        model = ET.fromstring(archive.read("3D/3dmodel.model"))
    assert model.get("unit", "millimeter") == "millimeter"
    items = model.findall("{*}build/{*}item")
    assert len(items) == count, (name, len(items))
    poses = {item.attrib["transform"] for item in items}
    assert len(poses) == count
    objects = {o.attrib["id"]: o for o in model.findall("{*}resources/{*}object")}
    sizes = Counter()
    for item in items:
        obj = objects[item.attrib["objectid"]]
        vertices = [tuple(float(v.attrib[k]) for k in "xyz")
                    for v in obj.findall(".//{*}vertex")]
        assert vertices
        sizes[tuple(round(max(a) - min(a), 3) for a in zip(*vertices))] += 1
        if name != "sets":
            assert {round(2 * hypot(x, y), 3) for x, y, _ in vertices} == {5.4, 12}
    if name == "sets":
        assert sizes == {(100, 64, 29.6): 2, (100, 64, 5.4): 2}, sizes
    else:
        assert all(z == 2 for _, _, z in sizes)
    print(name, "3MF:", count, "separate placements")
