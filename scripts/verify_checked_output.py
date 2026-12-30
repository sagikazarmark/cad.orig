"""Verify physical features in checked-output.mjs downloads with an independent reader."""
from collections import Counter
from io import BytesIO
from itertools import combinations
from math import hypot, isclose, pi
from pathlib import Path
import json
import os
import subprocess
import sys
from tempfile import TemporaryDirectory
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


for file, bore in [("copy-6.6",6.6), ("copy-7.7",7.7), ("branch-a",6.2), ("branch-b",7.4)]:
    v = volume(step(file))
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


shape = step("centred")
assert list(cylinders(shape)) == [(10, 4, 0, 6)]
assert isclose(volume(shape), (20 * 10 - pi * 4) * 6, abs_tol=1e-5)
assert abs(volume(step("named-0")) - volume(step("named-1"))) > 8000
print("STEP: centred Ø4 through 6 mm, distinct long-ID solids")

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

for name, bores in {
    "preserved": [(0, 4, 1.5, 3.8), (0, 7, 3.8, 5)],
    "converted": [(0, 4, 0, 3.8), (0, 7, 3.8, 5)],
    "plain": [(0, 4, 0, 5)],
}.items():
    shape = step(name)
    assert sorted(cylinders(shape)) == bores, list(cylinders(shape))
    expected = 6000 - sum(pi * (d / 2)**2 * (hi-lo) for _, d, lo, hi in bores)
    assert isclose(volume(shape), expected, abs_tol=1e-5), volume(shape)
    print(f"{name}: {volume(shape):.5f} mm³, bores {bores}")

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

for name, count in {"override":2, "partial":2, "unchecked":2, "eight":7, "nine":8, "checked-nine":8}.items():
    with ZipFile(root / f"{name}.3mf") as archive:
        model = ET.fromstring(archive.read("3D/3dmodel.model"))
        assert len(model.findall("{*}build/{*}item")) == count, name
with ZipFile(root / "coupon.zip") as archive, ZipFile(BytesIO(archive.read("plate.3mf"))) as plate:
    model = ET.fromstring(plate.read("3D/3dmodel.model"))
    head = model.find('{*}resources/{*}object[@name="head"]')
    diameters = Counter(round(2 * hypot(float(v.get("x")), float(v.get("z")) + 4.5), 4)
                        for v in head.findall(".//{*}vertex"))
    assert diameters.most_common(1)[0][0] == 3.8, diameters
print("3MF: 2 enclosure pieces; 7/8 assembly pieces; coupon bore Ø3.8 mm")

def mesh_model(archive):
    return ET.fromstring(archive.read("3D/3dmodel.model"))


def row_size(path):
    with ZipFile(path) as archive:
        model = mesh_model(archive)
    objects = {o.get("id"): o for o in model.findall("{*}resources/{*}object")}
    items = model.findall("{*}build/{*}item")
    assert len(items) == 8
    bounds = [[], [], []]
    for item in items:
        transform = list(map(float, item.get("transform").split()))
        for vertex in objects[item.get("objectid")].findall(".//{*}vertex"):
            coords = [float(vertex.get(k)) for k in "xyz"] + [1]
            for axis, values in enumerate(bounds):
                values.append(sum(a*b for a, b in zip(coords, transform[axis::3], strict=True)))
    return [max(values)-min(values) for values in bounds]


def check_prototype(path):
    with ZipFile(path) as archive:
        geometry = [f for f in archive.namelist() if f.endswith((".step", ".glb", ".stl", ".3mf"))]
        assert geometry and all("-fit-override." in f for f in geometry), geometry
        if "manifest.json" in archive.namelist():
            manifest = archive.read("manifest.json")
            assert json.loads(manifest)["export"]["prototype"] == "fit-override"
            assert b"hardware_mm" not in manifest


check_prototype(root / "override-plates.zip")
check_prototype(root / "override-bundle.zip")
if cad := os.getenv("CAD"):
    with TemporaryDirectory(dir=root) as temp:
        target = Path(temp)
        raw = [cad, "generate", root / "nine.json", "--format", "3mf,zip", "--out", target/"raw", "--json"]
        rejected = subprocess.run(raw, capture_output=True, text=True)
        assert rejected.returncode and "--accept-fit-conflict" in rejected.stdout + rejected.stderr
        assert not (target/"raw").exists()
        job = json.loads(subprocess.check_output(raw + ["--accept-fit-conflict"]))
        assert job["fit"]["status"] == "conflict" and "5876.78" in job["fit"]["reason"]
        assert job["export"]["layout"] == "unarranged_row"
        assert isclose(job["export"]["print_size_mm"][0], 490.9946, abs_tol=0.001)
        measured = row_size(target/"raw/assembly-fit-override.3mf")
        for a,b in zip(measured, job["export"]["print_size_mm"], strict=True):
            assert isclose(a, b, abs_tol=1e-5), (a,b)
        check_prototype(target/"raw/bundle-fit-override.zip")
        for reset, count in [(False, 6), (True, 1)]:
            dest = target / str(count)
            flags = ["--reset-changed"] if reset else []
            job = json.loads(subprocess.check_output([
                cad, "prepare", "arrange", root/"six.json", "--review", "--out", dest, "--json", *flags
            ]))
            assert job["review"]["included_before"] == 6 and job["review"]["included_after"] == count
            assert job["plates"] == [{"plate": 1, "quantity": count}]
        subprocess.check_call([cad, "prepare", "export", target/"6/project.cadproject.json",
                               "--plate", "1", "--out", target/"cli"], stdout=subprocess.DEVNULL)
        with ZipFile(root/"six.3mf") as browser, ZipFile(target/"cli/plate-001.3mf") as cli:
            placements = []
            for archive in (browser, cli):
                model = mesh_model(archive)
                items = model.findall("{*}build/{*}item")
                assert len(items) == 6 and len({i.get("transform") for i in items}) == 6
                placements.append([i.attrib for i in items])
                radii = [hypot(float(v.get("x")), float(v.get("y"))) for v in model.findall(".//{*}vertex")]
                assert isclose(min(radii), 3.7, abs_tol=1e-5)
                assert isclose(max(radii), 6, abs_tol=1e-5)
            assert placements[0] == placements[1]
        print("CLI: raw overlap refused; marked row measured; six reviewed placements match browser")
    source = root / "with-plan.json"
    result = json.loads(subprocess.check_output([cad, "prepare", "validate", source, "--json"]))
    assert result["prediction"]["status"] == "no_risk_detected"
    assert result["fit"]["status"] == "conflict"
    with TemporaryDirectory(dir=root) as temp:
        destination = Path(temp) / "job"
        export = [cad, "prepare", "export", source, "--plate", "1", "--out", destination, "--json"]
        for flags in ([], ["--accept-unchecked-fit", "--accept-recentering"]):
            rejected = subprocess.run(export + flags, capture_output=True, text=True)
            assert rejected.returncode and "--accept-fit-conflict" in rejected.stdout + rejected.stderr
            assert not destination.exists()
        job = json.loads(subprocess.check_output(export + ["--accept-fit-conflict"]))
        assert job["fit"] == result["fit"]
        with ZipFile(destination / "plate-001-fit-override.3mf") as archive:
            model = ET.fromstring(archive.read("3D/3dmodel.model"))
            assert len(model.findall("{*}build/{*}item")) == 6
        subprocess.check_call([cad, "prepare", "export", source, "--all", "--accept-fit-conflict",
                               "--out", Path(temp)/"all"], stdout=subprocess.DEVNULL)
        check_prototype(Path(temp)/"all/plates-fit-override.zip")
    print("CLI: saved hardware conflict blocked; explicit override marked all six pieces")
    with TemporaryDirectory(dir=root) as temp:
        plan = Path(temp) / "plan"
        result = json.loads(subprocess.check_output([
            cad, "prepare", "arrange", root / "nine.json", "--out", plan, "--json"
        ]))
        assert result["fit"]["status"] == "conflict" and "5876.78" in result["fit"]["reason"]
        destination = Path(temp) / "job"
        rejected = subprocess.run([
            cad, "prepare", "export", plan / "project.cadproject.json", "--all", "--out", destination,
            "--accept-recentering", "--accept-unchecked-fit"
        ], capture_output=True, text=True)
        assert rejected.returncode and "--accept-fit-conflict" in rejected.stdout + rejected.stderr
        assert not destination.exists()
    print("CLI: full check found the nine-instance overlap and blocked the plate ZIP")
