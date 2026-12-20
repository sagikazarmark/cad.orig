"""Read the pinned private v3.4 handoff in memory. Emit measurements only."""
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from math import dist, hypot
from pathlib import Path
import struct
import xml.etree.ElementTree as ET
from zipfile import ZipFile

import OCP
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
from OCP.Bnd import Bnd_Box
from OCP.GProp import GProp_GProps
from OCP.GeomAbs import GeomAbs_Cylinder, GeomAbs_Plane
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_FACE, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt, gp_Trsf


ARCHIVE = Path("NUC-rackmount-v3.4.zip")
DIGEST = "28ec4724c65b35ed5650e3ffd57a0f583208c343ada9751763819352e9168a0d"


def shapes(shape, kind):
    explorer = TopExp_Explorer(shape, kind)
    while explorer.More():
        yield explorer.Current()
        explorer.Next()


def rounded(values):
    return tuple(round(v, 6) or 0 for v in values)


def bounds(shape):
    box = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, box)
    return rounded(box.CornerMin().Coord() + box.CornerMax().Coord())


def surfaces(solid):
    """Planar face bounds and axial cylinders: transverse centre, radius, axial extent."""
    planes, cylinders = [], []
    for face in shapes(solid, TopAbs_FACE):
        surface = BRepAdaptor_Surface(TopoDS.Face(face))
        if surface.GetType() == GeomAbs_Plane:
            planes.append(bounds(face))
        if surface.GetType() == GeomAbs_Cylinder:
            c = surface.Cylinder()
            direction = c.Axis().Direction().Coord()
            for i, v in enumerate(direction):
                if abs(v) > .999999:
                    u, w = [p for j, p in enumerate(c.Location().Coord()) if i != j]
                    b = bounds(face)
                    cylinders.append(("xyz"[i], *rounded((u, w, c.Radius(), b[i], b[i+3]))))
    return planes, cylinders


def rack(planes, cylinders, left):
    # Global print coordinates: ear slots run along Y, joint bores along X.
    slots = sorted((x, z) for a, x, z, r, lo, hi in cylinders
                   if (a, r, lo, hi) == ("y", 3.25, 0, 4))
    joint = sorted((y, z, lo, hi) for a, y, z, r, lo, hi in cylinders
                   if a == "x" and r == 2.6)
    assert len(slots) == 4 and len(joint) == 3
    assert [p[:2] for p in joint] == [(13, 22.25), (36, 12), (36, 32.5)]
    if left:
        # Flat bottoms of the three hexagonal nut pockets.
        pockets = [b for b in planes if b[0] == b[3] == -1.4]
        assert len(pockets) == 3 and all(abs(b[5]-b[2]-7.9) < 1e-5 for b in pockets)
    else:
        assert sum(a == "x" and (r, lo, hi) == (4.75, 3.4, 6)
                   for a, _, _, r, lo, hi in cylinders) == 3
    return dict(slot_ends_xz=slots, joint_yz_xmin_xmax=joint)


def seating(solid, planes, cylinders, name, centre):
    """Check independent section dimensions and empty rectangular keep-outs."""
    width, depth = (115, 111) if name.startswith("NUC7") else (117, 112)
    mid = 4.5 + depth/2
    vertical = [(round(x-centre, 6), y, r, lo, hi)
                for a, x, y, r, lo, hi in cylinders if a == "z"]
    feet = sorted((x, y) for x, y, r, lo, hi in vertical if (r, lo, hi) == (6.65, 0, 5))
    rows = (14.6, 105.4) if width == 115 else (15.55, 106.4)
    assert feet == [(x, y) for x in (-47.5, 47.5) for y in rows], feet
    for y in (mid-42.5, mid+42.5):
        assert (0, y, 3.25, 0, 2) in vertical and (0, y, 2.1, 2, 5) in vertical
    corners = {(x, y) for x, y, r, lo, hi in vertical if (r, lo, hi) == (3, 0, 5)}
    assert len(corners) == 32
    for x, dy, w, d in [(-32,-20,18,39), (-12,-20,13,39), (9,-20,11,39),
                        (30,-20,24,39), (-32,23,18,36), (-16,23,8,36),
                        (5.5,26,13,24), (26,23,18,36)]:
        for u in (-1, 1):
            for v in (-1, 1):
                corners.remove((x+u*(w/2-3), mid+dy+v*(d/2-3)))

    guides = sorted(x for x, y, z, X, Y, Z in planes
                    if x == X and z == 5 and Y-y > 100)
    stops = sorted({y for x, y, z, X, Y, Z in planes
                    if y == Y and z == 5 and abs(X-x-10.4) < 1e-5})
    rear = sorted(x for x, y, z, X, Y, Z in planes if x == X and z == 5 and Z == 15)
    levels = {z for x, y, z, X, Y, Z in planes if z == Z}
    assert {0, 5, 8.5, 11, 17, 33} <= levels, levels
    assert len(guides) == len(stops) == len(rear) == 2
    spans = rounded((guides[1]-guides[0], stops[1]-stops[0], rear[1]-rear[0]))
    assert spans == (width+.4, depth+.6, width-22.6), spans

    # Re-express the supplied check.py envelopes as corners (local print frame).
    boxes = [(-width/2, 4.5, 5, width/2, depth+4.5, 55),
             (-48, -16, 13.25, 48, 6, 57.25),
             (-45, depth+3.5, 10.25, 45, depth+28.5, 57.25),
             (-18, depth+3.5, 12.25, 18, depth+28.5, 23.25)]
    for side in (-1, 1):
        x = side*(width/2+19)
        boxes.append((x-20, mid-42.5, 9.75, x+20, mid+45.5, 57.25))
    for l, r, f, b in [(32.5,40,-24,-16.5), (20,29,-24,-15),
                       (2.5,10,29,36.5), (-38,-29,27.5,36.5)]:
        boxes.append((l-.3, mid+f-.6, -3.75, r+.3, mid+b+.6, 6.25))
    for x, y, z, X, Y, Z in boxes:
        box = BRepPrimAPI_MakeBox(gp_Pnt(centre+x, y, z), gp_Pnt(centre+X, Y, Z)).Solid()
        common = BRepAlgoAPI_Common(solid, box)
        assert common.IsDone() and not list(shapes(common.Shape(), TopAbs_SOLID)), (name, x, y, z)
    return dict(guide_stop_rear_spans=spans, foot_xy=feet, vent_corners=32,
                clear_boxes=len(boxes), hold_down_y=[mid-42.5, mid+42.5])


def measure_step(data, name):
    reader = STEPControl_Reader()
    assert reader.ReadStream(name, BytesIO(data)) == IFSelect_RetDone and reader.TransferRoots()
    shape = reader.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(), name
    solids = sorted(shapes(shape, TopAbs_SOLID), key=bounds)
    blank = name == "19-inch-blank.step"
    assert len(solids) == (2 if blank else 1)
    result = []
    for solid in solids:
        record = dict(step_bounds=bounds(solid))
        is_rack = blank or name.endswith(("-left.step", "-right.step"))
        if is_rack:
            transform = gp_Trsf()
            transform.SetValues(1,0,0,0, 0,0,1,0, 0,-1,0,22.25)
            solid = BRepBuilderAPI_Transform(solid, transform).Shape()
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, props, 1e-8)
        planes, cylinders = surfaces(solid)
        record.update(print_bounds=bounds(solid), volume_mm3=round(props.Mass(), 6),
                      faces=len(list(shapes(solid, TopAbs_FACE))))
        centre = 0
        if is_rack:
            left = bounds(solid)[0] < -1
            centre = -120.65 if left else 120.65
            record["interface"] = rack(planes, cylinders, left)
        if name.startswith("NUC"):
            record["fit"] = seating(solid, planes, cylinders, name, centre)
        if name.startswith("BEH"):
            assert {c[3:] for c in cylinders} == {(2.1, 0, 1.2), (4.5, 0, 1.2)}
        if name.startswith("coupon"):
            assert {c[3:] for c in cylinders} == {(3.25, 0, 2), (2.1, 2, 5)}
        result.append(record)
    return result


def triangles(data):
    count, = struct.unpack_from("<I", data, 80)
    assert len(data) == 84 + 50*count
    for t in struct.iter_unpack("<12x9f2x", memoryview(data)[84:]):
        yield t[:3], t[3:6], t[6:]


def measure_stl(data, step):
    edges = Counter()
    volume = 0
    for a, b, c in triangles(data):
        u, v = ([x-y for x, y in zip(p, a)] for p in (b, c))
        cross = [u[i-2]*v[i-1]-u[i-1]*v[i-2] for i in range(3)]
        assert hypot(*cross) > 0
        volume += sum(x*y for x, y in zip(a, cross))/6
        edges.update(((a,b), (b,c), (c,a)))
    assert all(n == edges[b,a] == 1 for (a,b), n in edges.items())
    points = {p for p, q in edges}
    limits = tuple(fn(axis) for fn in (min, max) for axis in zip(*points))
    delta = (volume/step["volume_mm3"]-1)*100
    assert dist(limits, step["print_bounds"]) < .01 and abs(delta) < .1, (limits, delta)
    return dict(triangles=len(edges)//3, vertices=len(points), bounds=rounded(limits),
                volume_mm3=round(volume, 6), error_percent=round(delta, 6))


def project(data, archive, meshes):
    with ZipFile(BytesIO(data)) as package:
        assert package.testzip() is None
        model = ET.fromstring(package.read("3D/3dmodel.model"))
        cfg = ET.fromstring(package.read("Metadata/model_settings.config"))
        settings = json.loads(package.read("Metadata/project_settings.config"))
    assert model.get("unit") == "millimeter"
    assert model.findtext("{*}metadata[@name='License']") == "BY-NC-SA"
    objects = {o.get("id"): o for o in model.find("{*}resources")}
    plates = []
    for i, (plate, item) in enumerate(zip(cfg.findall("plate"), model.find("{*}build"), strict=True)):
        oid = item.get("objectid")
        assert plate.find(".//metadata[@key='object_id']").get("value") == oid
        name = plate.find("metadata[@key='plater_name']").get("value")+".stl"
        component, = objects[oid].find("{*}components")
        identity = [1,0,0, 0,1,0, 0,0,1]
        assert list(map(float, component.get("transform").split())) == identity+[0,0,0]
        tf = list(map(float, item.get("transform").split()))
        assert tf[:9] == identity
        mesh = objects[component.get("objectid")].find("{*}mesh")
        points = [tuple(float(p.get(k)) for k in "xyz") for p in mesh.find("{*}vertices")]
        assert len(points) == meshes[name]["vertices"]
        b = meshes[name]["bounds"]
        mid = [(a+c)/2 for a, c in zip(b[:3], b[3:])]
        bed = [tf[9]-307.2*(i%2), tf[10]+307.2*(i//2), tf[11]]
        limits = rounded(fn(axis)+d for fn in (min, max) for axis, d in zip(zip(*points), bed))
        assert min(limits) >= -1e-5 and max(limits) <= 256 and abs(limits[2]) < 1e-5
        error = painted = 0
        for face, stl in zip(mesh.find("{*}triangles"), triangles(archive.read(name)), strict=True):
            for k, expected in zip(("v1","v2","v3"), stl):
                point = points[int(face.get(k))]
                error = max(error, dist(point, [x-y for x, y in zip(expected, mid)]))
            if "paint_supports" in face.attrib:
                assert face.get("paint_supports") == "4"
                assert all(abs(x) < 15.01 and y > 3.99 and z < 8.01 for x, y, z in stl)
                painted += 1
        assert error < 1e-6 and bool(painted) == (settings["enable_support"] == "1")
        plates.append(dict(stl=name, bed_bounds=limits, paint_faces=painted,
                           max_vertex_delta_mm=round(error, 9)))
    keys = ("printer_settings_id", "filament_settings_id", "layer_height", "wall_loops",
            "sparse_infill_density", "enable_support", "support_type", "support_on_build_plate_only",
            "support_top_z_distance", "support_interface_top_layers")
    return dict(plates=plates, settings={k: settings[k] for k in keys})


def main():
    if not __debug__:
        raise SystemExit("Assertions required; disable Python optimization")
    data = ARCHIVE.read_bytes()
    assert sha256(data).hexdigest() == DIGEST
    with ZipFile(BytesIO(data)) as archive:
        assert archive.testzip() is None
        names = sorted(archive.namelist())
        steps = {n: measure_step(archive.read(n), n) for n in names if n.endswith(".step")}
        meshes = {n: measure_stl(archive.read(n), steps[n[:-4]+".step"][0])
                  for n in names if n.endswith(".stl")}
        projects = {n: project(archive.read(n), archive, meshes) for n in names if n.endswith(".3mf")}
        for name, records in steps.items():
            if name.startswith("NUC") and not name.endswith("-test.step"):
                blank = steps["19-inch-blank.step"][int("right" in name)]
                assert records[0]["interface"] == blank["interface"]
        assert {p["stl"] for j in projects.values() for p in j["plates"]} == {
            n for n in meshes if n.startswith("NUC")}
        notes = [n for n in names if n.endswith((".md", ".py", ".txt"))]
    print(json.dumps(dict(archive=ARCHIVE.name, sha256=DIGEST, ocp=OCP.__version__,
                          notes=notes, step=steps, stl=meshes, projects=projects), indent=2))


if __name__ == "__main__":
    main()
