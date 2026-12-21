"""Verify a native or worker bundle, optionally comparing two builds of one Design."""
import argparse
from collections import defaultdict
from hashlib import sha256
from io import BytesIO
from itertools import combinations, product
import json
import math
from pathlib import Path
import re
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
from OCP.collections import Sequence_TCollection_AsciiString as Sequence
from OCP.GeomAbs import GeomAbs_Cylinder, GeomAbs_Plane
from OCP.GProp import GProp_GProps
from OCP.gp import gp_Pnt, gp_Trsf
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_FACE, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS


def close(actual, expected, tolerance=1e-5):
    assert len(actual) == len(expected) and all(
        abs(a-b) <= tolerance for a, b in zip(actual, expected)
    ), (actual, expected, tolerance)


def rounded(values):
    return tuple(round(v, 6) or 0 for v in values)


def bounds(points):
    axes = list(zip(*points))
    return tuple(fn(axis) for fn in (min, max) for axis in axes)


def matrix(pose):
    """3MF row vectors. Rows are the images of the basis, then translation."""
    x, y, z = map(math.radians, pose["rotation"])
    a, b, c = map(math.cos, (x, y, z))
    u, v, w = map(math.sin, (x, y, z))
    return (b*c, b*w, -v, u*v*c-a*w, u*v*w+a*c, u*b,
            a*v*c+u*w, a*v*w-u*c, a*b, *pose["translation"])


IDENTITY = (1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0)


def apply(m, p):
    x, y, z = p
    return (x*m[0]+y*m[3]+z*m[6]+m[9], x*m[1]+y*m[4]+z*m[7]+m[10],
            x*m[2]+y*m[5]+z*m[8]+m[11])


def shapes(shape, kind):
    it = TopExp_Explorer(shape, kind)
    while it.More():
        yield it.Current()
        it.Next()


def box(shape):
    b = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, b)
    return rounded(b.CornerMin().Coord() + b.CornerMax().Coord())


def disjoint(a, b):
    common = BRepAlgoAPI_Common(a, b)
    assert common.IsDone() and not list(shapes(common.Shape(), TopAbs_SOLID)), (box(a), box(b))


def step(archive, name, count):
    reader = STEPControl_Reader()
    assert reader.ReadStream(name, BytesIO(archive.read(name))) == IFSelect_RetDone
    lengths = Sequence()
    reader.FileUnits(lengths, Sequence(), Sequence())
    assert lengths.Length() and all(lengths.Value(i+1).ToCString() == "millimetre"
                                    for i in range(lengths.Length()))
    assert reader.TransferRoots() == reader.NbRootsForTransfer() > 0
    shape = reader.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(), name
    solids = list(shapes(shape, TopAbs_SOLID))
    assert len(solids) == count, (name, len(solids), count)
    for a, b in combinations(solids, 2):
        disjoint(a, b)
    return solids


def measure(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, 1e-8)
    assert props.Mass() > 0
    return dict(bounds_mm=box(shape), centroid_mm=rounded(props.CentreOfMass().Coord()),
                volume_mm3=round(props.Mass(), 6), faces=len(list(shapes(shape, TopAbs_FACE))))


def surfaces(solid):
    """Measure axial cylinders as (centre across axis, radius, axial limits)."""
    planes, cylinders = [], defaultdict(list)
    for face in shapes(solid, TopAbs_FACE):
        surface = BRepAdaptor_Surface(TopoDS.Face(face))
        if surface.GetType() == GeomAbs_Plane:
            planes.append(box(face))
        elif surface.GetType() == GeomAbs_Cylinder:
            c = surface.Cylinder()
            for i, d in enumerate(c.Axis().Direction().Coord()):
                if abs(d) > .999999:
                    xy = [p for j, p in enumerate(c.Location().Coord()) if i != j]
                    b = box(face)
                    cylinders["xyz"[i]].append(rounded((*xy, c.Radius(), b[i], b[i+3])))
    return planes, cylinders


def enclosure(p, parts):
    w, d, h, t = (p[k] for k in ("width", "depth", "height", "wall"))
    r, lip, gap = p["corner_radius"], p["lip_depth"], p["clearance"]
    rim = h-t
    close(box(parts["base"]), (0, 0, 0, w, d, rim))
    close(box(parts["lid"]), (0, 0, -lip, w, d, t))
    planes, base = surfaces(parts["base"])
    _, lid = surfaces(parts["lid"])
    base_expected, lid_expected = [], []
    for x, y in product((r, w-r), (r, d-r)):
        base_expected.extend([(x, y, r, 0, rim), (x, y, r-t, t, rim)])
        lid_expected.extend([(x, y, r, 0, t), (x, y, r-t-gap, -lip, 0),
                             (x, y, r-t-gap-1.6, -lip, 0)])
    posts = {"none": 0, "diagonal": 2, "four_corners": 4}[p["boss_pattern"]]
    a = max(r, t+gap+6.6)
    for x, y in [(a, a), (w-a, d-a), (a, d-a), (w-a, a)][:posts]:
        base_expected.extend([(x, y, 4, t, rim), (x, y, 1.25, t, rim)])
        lid_expected.append((x, y, 1.7, 0, t))
    slots = p["vent_count"] if p["ventilation"] else 0
    width = p["vent_width"]
    end = (d-p["vent_length"]+width)/2
    for i in range(slots):
        x = w/2 + (2*i+1-slots)*width
        lid_expected.extend((x, y, width/2, 0, t) for y in (end, d-end))
    for actual, expected in [(base["z"], base_expected), (lid["z"], lid_expected)]:
        assert sorted(actual) == sorted(map(rounded, expected)), (actual, expected)
    edges = [b for b in planes if b[1] == 0 and b[4] == round(t, 6) and b[0] == b[3]]
    if p["cutout"]:
        x, z = w/2+p["cutout_offset"], (rim-lip+t)/2
        dx, dz = p["cutout_width"]/2, p["cutout_height"]/2
        assert sorted(edges) == [rounded((u, 0, z-dz, u, t, z+dz)) for u in (x-dx, x+dx)]
    else:
        assert not edges
    return dict(lip_gap_mm=gap, paired_holes=posts, slots=slots, cutout=bool(edges))


def rack_panel(name, planes, cylinders):
    left = name == "left"
    for z, x in product((6.375, 38.125), (109.462, 115.962)):
        assert (-x if left else x, z, 3.25, 0, 4) in cylinders["y"]
    for y, z in ((13, 22.25), (36, 12), (36, 32.5)):
        if left:
            assert (y, z, 2.6, 119.25, 120.65) in cylinders["x"]
            assert any(x == X == 119.25 and abs(Y+b-2*y) < 1e-5 and
                       abs(Z+c-2*z) < 1e-5 and abs(Z-c-7.9) < 1e-5
                       for x, b, c, X, Y, Z in planes)
        else:
            assert (y, z, 2.6, -120.65, -117.25) in cylinders["x"]
            assert (y, z, 4.75, -117.25, -114.65) in cylinders["x"]


def rack_bay(p, name, device, solid):
    w, d, pitch, shift = {"nuc7": (115, 111, 90.8, 0), "nuc8": (117, 112, 90.85, .475)}[device]
    mid = 4.2+p["end_clearance"]+d/2
    half = w/2+p["side_clearance"]
    top = 5+p["post_height"]
    planes, cyl = surfaces(solid)
    radius = half+4 if name == "tray" else 120.65
    close(box(solid), (-radius, 0, 0, radius, 2*mid, top if name == "tray" else 44.5))
    if name != "tray":
        rack_panel(name, planes, cyl)
    guides = sorted(x for x, y, z, X, Y, Z in planes if x == X and z == 5 and Y-y > 100)
    stops = sorted(y for x, y, z, X, Y, Z in planes if y == Y and z == 5 and abs(X-x-10.4) < 1e-5)
    close(guides, (-half, half))
    close(stops, (4.2, 4.2, 2*mid-4.2, 2*mid-4.2))
    assert round(top, 6) in {z for x, y, z, X, Y, Z in planes if z == Z}
    envelope = BRepPrimAPI_MakeBox(gp_Pnt(-w/2, mid-d/2, 5), gp_Pnt(w/2, mid+d/2, 55))
    disjoint(solid, envelope.Solid())
    rows = (mid+shift-pitch/2, mid+shift+pitch/2)
    expected = [(x, y, 6.25+p["foot_clearance"], 0, 5) for x, y in product((-47.5, 47.5), rows)]
    if p["hold_downs"]:
        for y in (mid-42.5, mid+42.5):
            expected.extend(recess(p, y))
    if p["ventilation"]:
        # R3 corner centres measured relative to the chassis centre (reference.md).
        for x1, x2, y1, y2 in [(-38, -26, -36.5, -3.5), (-15.5, -8.5, -36.5, -3.5),
                               (6.5, 11.5, -36.5, -3.5), (21, 39, -36.5, -3.5),
                               (-38, -26, 8, 38), (-17, -15, 8, 38),
                               (2, 9, 17, 35), (20, 32, 8, 38)]:
            expected.extend((x, mid+y, 3, 0, 5) for x, y in product((x1, x2), (y1, y2)))
    holes = [c for c in cyl["z"] if c[3] >= 0 and c[4] <= 5]
    assert sorted(holes) == sorted(map(rounded, expected)), (holes, expected)
    return dict(guide_span_mm=round(guides[1]-guides[0], 6), stop_span_mm=round(stops[-1]-stops[0], 6),
                foot_rows_mm=rounded(rows), vents=8 if p["ventilation"] else 0,
                screw_paths=2 if p["hold_downs"] else 0)


def recess(p, y):
    return [(0, y, p["recess_diameter"]/2, 0, p["recess_depth"]), (0, y, 2.1, p["recess_depth"], 5)]


def washer(p, ring):
    outer, inner, h = p["outside_diameter"]/2, p["bore"]/2, p["thickness"]
    close(box(ring), (-outer, -outer, 0, outer, outer, h))
    assert sorted(surfaces(ring)[1]["z"]) == [rounded((0, 0, r, 0, h)) for r in (inner, outer)]
    close([measure(ring)["volume_mm3"]], [math.pi*(outer**2-inner**2)*h])
    return dict(outside_diameter_mm=2*outer, bore_mm=2*inner, radial_wall_mm=round(outer-inner, 6),
                thickness_mm=h)


def mounting_plate(p, solid):
    x, y, h = p["width"]/2, p["depth"]/2, p["thickness"]
    pitch, radius = p["spacing"], p["bore"]/2
    close(box(solid), (-x, -y, 0, x, y, h))
    planes, cylinders = surfaces(solid)
    assert sorted(cylinders["z"]) == [rounded((u, 0, radius, 0, h)) for u in (-pitch/2, pitch/2)]
    # The two notch walls distinguish +X,+Y from the other three corners.
    assert rounded((x-9, y-5, 0, x-9, y, h)) in planes, "missing +X,+Y notch wall"
    assert rounded((x-9, y-5, 0, x, y-5, h)) in planes, "missing +X,+Y notch wall"
    close([measure(solid)["volume_mm3"]], [(4*x*y-9*5-2*math.pi*radius**2)*h])
    return dict(width_mm=2*x, depth_mm=2*y, thickness_mm=h, spacing_mm=pitch,
                bore_mm=2*radius, notch_mm=[9, 5])


def comparable_design(design):
    """Compare v1 with Studio's lossless migration; keep reports in their original versions."""
    if design["model"] != "assembly":
        return design
    doc = design["parameters"]
    instances = []
    for source in doc["instances"]:
        item = source.copy()
        if design["model_version"] == 1:
            item["rotation"] = [0, 0, item["rotation"]]
        item.setdefault("attachment", None)
        instances.append(item)
    return dict(design, model_version=2, parameters=dict(doc, instances=instances))


def assembly_components(design, manifest, world=None):
    """Bind the export to the saved document before using any manifest poses or flags."""
    assert design["model_version"] in (1, 2)
    doc = design["parameters"]
    components = {}
    for d, part in zip(doc["definitions"], manifest["parts"], strict=True):
        assert d["id"] == part["id"] and d["reference"] is part["reference"]
        assert type(d["reference"]) is bool
        c = d["component"]
        assert c["format_version"] == c["model_version"] == 1 and c["model"] in ("plate", "washer")
        assert part["print"] == {"rotation": [0, 0, 0], "translation": [0, 0, 0]}
        components[d["id"]] = c
    seen = set()
    for source, item in zip(doc["instances"], manifest["instances"], strict=True):
        assert source["id"] == item["id"] and item["id"] not in seen
        seen.add(item["id"])
        assert item["name"] == source["name"]
        assert manifest["parts"][item["part"]]["id"] == source["definition"]
        if design["model_version"] == 1:
            assert "attachment" not in source
            assert item["pose"] == {"translation": source["translation"], "rotation": [0, 0, source["rotation"]]}
        elif source.get("attachment") is not None:
            assert world is not None, "Use verify3.py for attached assemblies"
            close(matrix(item["pose"]), world[source["id"]], 1e-9)
        else:
            assert len(source["rotation"]) == 3
            assert item["pose"] == {"translation": source["translation"], "rotation": source["rotation"]}
    return components


def component_dimensions(component, solid, pose=IDENTITY):
    """Undo placement on the actual assembly STEP solid and re-measure its features."""
    if pose != IDENTITY:
        transform = gp_Trsf()
        transform.SetValues(*pose[0::3], *pose[1::3], *pose[2::3])
        solid = BRepBuilderAPI_Transform(solid, transform.Inverted()).Shape()
    check = {"plate": mounting_plate, "washer": washer}[component["model"]]
    return check(component["parameters"], solid)


def reference_extents(component, pose):
    """A rotated ring or notched plate need not reach its transformed box corners."""
    p = component["parameters"]
    if component["model"] == "washer":
        r = p["outside_diameter"]/2
        # A tilted circle projects to radius r*hypot(local X_i, local Y_i) on axis i.
        radius = [r*math.hypot(pose[i], pose[i+3]) for i in range(3)]
        return [tuple(x+sign*d for x, d in zip(apply(pose, (0, 0, h)), radius))
                for h, sign in product((0, p["thickness"]), (-1, 1))]
    x, y = p["width"]/2, p["depth"]/2
    outline = [(-x, -y), (x, -y), (x, y-5), (x-9, y), (-x, y)]
    return [apply(pose, (u, v, h)) for (u, v), h in product(outline, (0, p["thickness"]))]


def mechanics(design, parts, instances, references):
    p = design["parameters"]
    expected = []
    if design["model"] == "enclosure":
        result = enclosure(p, parts)
        expected = [("base", 0, 0, 0), ("lid", 0, 0, p["height"]-p["wall"])]
    elif design["model"] == "washer":
        result = washer(p, parts["washer"])
        expected = [("washer", 0, 0, 0)]
    elif design["model"] == "nuc-gauge":
        w, d, pitch = {"nuc7": (115, 117, 90.8), "nuc8": (117, 118, 90.85)}[p["device"]]
        r = w/2+p["clearance"]
        close(box(parts["gauge"]), (-r-4, 0, 0, r+4, d, 10))
        planes, cyl = surfaces(parts["gauge"])
        close(sorted(x for x, y, z, X, Y, Z in planes if x == X), (-r-4, -r, r, r+4))
        assert sorted(cyl["z"]) == [rounded((x, y, 6.85, 0, 5))
                                    for x, y in product((-47.5, 47.5), ((d-pitch)/2, (d+pitch)/2))]
        expected = [("gauge", 0, 0, 0)]
        result = dict(guide_span_mm=2*r, foot_pitch_mm=pitch)
    elif design["model"] == "nuc-rackmount":
        layout = p["layout"]
        result = {}
        if layout == "coupon":
            close(box(parts["coupon"]), (-10, -8, 0, 10, 8, 5))
            assert sorted(surfaces(parts["coupon"])[1]["z"]) == sorted(map(rounded, recess(p, 0)))
            expected = [("coupon", 0, 0, 0)]
            result["coupon"] = dict(recess_depth_mm=p["recess_depth"])
        if "spacer" in parts:
            assert sorted(surfaces(parts["spacer"])[1]["z"]) == [(0, 0, 2.1, 0, 1.2), (0, 0, 4.5, 0, 1.2)]
        bays = {"paired": ["left", "right"], "coupon": []}.get(layout, [layout])
        devices = []
        for i, name in enumerate(bays):
            dev = p["right_device" if i else "device"]
            result[name] = rack_bay(p, name, dev, parts[name])
            x = {"left": -120.65, "right": 120.65, "tray": 0}[name]
            expected.append((name, x, 0, 0))
            if p["spacers"] and p["hold_downs"] and dev == "nuc8":
                expected.extend(("spacer", x, 60.2+p["end_clearance"]+dy, 5) for dy in (-42.5, 42.5))
            if p["show_devices"]:
                devices.append((dev, x, (59.7 if dev == "nuc7" else 60.2)+p["end_clearance"], 5))
        for (name, m), (dev, *xyz) in zip(references, devices, strict=True):
            assert name == dev
            close(m, (*IDENTITY[:9], *xyz))
    else:
        return "format checks only"
    assert len(instances) == len(expected)
    for (name, m), (part, *xyz) in zip(instances, expected):
        assert name == part
        close(m, (*IDENTITY[:9], *xyz))
    return result


def mesh_volume(vertices, faces):
    """One connected, oriented closed surface; the link of every vertex is a cycle."""
    links = [{} for _ in vertices]
    volume = 0.
    for i, j, k in faces:
        assert min(i, j, k) >= 0
        a, b, c = vertices[i], vertices[j], vertices[k]
        x, y, z = b[0]-a[0], b[1]-a[1], b[2]-a[2]
        u, v, w = c[0]-a[0], c[1]-a[1], c[2]-a[2]
        normal = (y*w-z*v, z*u-x*w, x*v-y*u)
        assert math.hypot(*normal) > 0, (a, b, c)
        volume += math.sumprod(a, normal)
        for p, q, r in ((i, j, k), (j, k, i), (k, i, j)):
            assert q not in links[p], ("repeated directed edge", p, q)
            links[p][q] = r
    seen = set()
    todo = [0]
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        ring = links[i]
        first = j = next(iter(ring))
        for _ in range(len(ring)):
            todo.append(j)
            assert j in ring, ("open edge or split link", vertices[i], vertices[j])
            j = ring.pop(j)
        assert j == first, ("open vertex link", i)
    assert len(seen) == len(vertices) and volume > 0, (len(seen), len(vertices), volume)
    return volume/6


def stl(data, points, faces):
    count, = struct.unpack_from("<I", data, 80)
    assert len(data) == 84+50*count and count == len(faces)
    vertices, triangles = {}, []
    records = struct.iter_unpack("<12fH", memoryview(data)[84:])
    for t, face in zip(records, faces, strict=True):
        assert abs(math.hypot(*t[:3])-1) < 1e-5
        tri = (t[3:6], t[6:9], t[9:12])
        for p, index in zip(tri, face):
            assert math.dist(p, points[index]) < 5e-5, (p, points[index])
        triangles.append(tuple(vertices.setdefault(p, len(vertices)) for p in tri))
    return mesh_volume(list(vertices), triangles)


def lib3mf_check(wrapper, data, meshes, items):
    import lib3mf
    model = wrapper.CreateModel()
    reader = model.QueryReader("3mf")
    reader.SetStrictModeActive(True)
    reader.ReadFromBuffer(data)
    assert reader.GetWarningCount() == 0 and model.GetUnit() == lib3mf.ModelUnit.MilliMeter
    objects = model.GetMeshObjects()
    assert objects.Count() == len(meshes)
    while objects.MoveNext():
        mesh = objects.GetCurrentMeshObject()
        vertices, faces = meshes[mesh.GetName()]
        assert mesh.GetTriangleCount() == len(faces) and mesh.GetVertexCount() == len(vertices)
        assert mesh.IsManifoldAndOriented(), mesh.GetName()
    build = model.GetBuildItems()
    assert build.Count() == len(items)
    for name, transform in items:
        assert build.MoveNext()
        item = build.GetCurrent()
        assert item.GetObjectResource().GetName() == name
        close([v for row in item.GetObjectTransform().Fields for v in row], transform, 5e-5)


def package(data, wrapper):
    with ZipFile(BytesIO(data)) as z:
        assert sorted(z.namelist()) == ["3D/3dmodel.model", "[Content_Types].xml", "_rels/.rels"]
        types = ET.fromstring(z.read("[Content_Types].xml"))
        ct = "{http://schemas.openxmlformats.org/package/2006/content-types}"
        assert types.tag == ct+"Types" and len(types) == 2
        assert {e.get("Extension"): e.get("ContentType") for e in types.findall(ct+"Default")} == {
            "model": "application/vnd.ms-package.3dmanufacturing-3dmodel+xml",
            "rels": "application/vnd.openxmlformats-package.relationships+xml"}
        rels = ET.fromstring(z.read("_rels/.rels"))
        rel = "{http://schemas.openxmlformats.org/package/2006/relationships}"
        assert rels.tag == rel+"Relationships" and len(rels) == 1
        start = rels[0]
        assert start.tag == rel+"Relationship" and start.get("Id")
        assert start.get("Type") == "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"
        assert start.get("Target") == "/3D/3dmodel.model" and start.get("TargetMode", "Internal") == "Internal"
        root = ET.fromstring(z.read(start.get("Target")[1:]))
    ns = "{http://schemas.microsoft.com/3dmanufacturing/core/2015/02}"
    assert root.tag == ns+"model" and root.get("unit") == "millimeter"
    resources, build = root
    assert resources.tag == ns+"resources" and build.tag == ns+"build"
    names, meshes, items = {}, {}, []
    for obj in resources:
        assert obj.tag == ns+"object" and obj.get("type") == "model"
        oid, name = int(obj.get("id")), obj.get("name")
        assert oid > 0 and oid not in names and name and name not in meshes
        names[oid] = name
        mesh, = obj
        assert mesh.tag == ns+"mesh"
        verts, tris = mesh
        assert verts.tag == ns+"vertices" and tris.tag == ns+"triangles"
        points = [(float(v.get("x")), float(v.get("y")), float(v.get("z")))
                  for v in verts if v.tag == ns+"vertex"]
        faces = [(int(t.get("v1")), int(t.get("v2")), int(t.get("v3")))
                 for t in tris if t.tag == ns+"triangle"]
        assert len(points) == len(verts) and len(faces) == len(tris)
        assert len(set(points)) == len(points) and all(math.isfinite(x) for p in points for x in p)
        meshes[name] = points, faces
    for item in build:
        assert item.tag == ns+"item"
        transform = tuple(map(float, item.get("transform").split()))
        assert len(transform) == 12 and all(map(math.isfinite, transform))
        items.append((names[int(item.get("objectid"))], transform))
    assert set(meshes) == {name for name, _ in items}
    if wrapper:
        lib3mf_check(wrapper, data, meshes, items)
    return meshes, items, names


def plate(meshes, items, parts):
    """Derive bed contact and row layout from transformed vertices."""
    x = 0.
    for name, transform in items:
        requested = matrix(parts[name]["print"])
        close(transform[:9], requested[:9])
        points = [apply(transform, p) for p in meshes[name][0]]
        b = bounds(points)
        if len(items) == 1:
            # A positive requested minimum XY is preserved for individual parts.
            origin = [max(0, b[i]-transform[i+9]+requested[i+9]) for i in (0, 1)]
        else:
            origin = [x, 0]
        close(b[:3], (*origin, 0))
        x = b[3]+5
        yield name, points, rounded(b)


def glb(data, meshes, instances, parts, check_normals=False):
    """Decode the single baked glTF mesh; compare every indexed corner in CAD coordinates."""
    magic, version, size, j, kind = struct.unpack_from("<4sIII4s", data)
    assert (magic, version, size, kind) == (b"glTF", 2, len(data), b"JSON") and j % 4 == 0
    doc = json.loads(data[20:20+j])
    n, kind = struct.unpack_from("<I4s", data, 20+j)
    binary = memoryview(data)[28+j:]
    assert kind == b"BIN\0" and n % 4 == 0 and n == len(binary)
    buffer, = doc["buffers"]
    assert "uri" not in buffer and 0 <= n-buffer["byteLength"] < 4
    assert doc["asset"]["version"] == "2.0" and doc["scene"] == 0
    assert doc["scenes"] == [{"nodes": [0]}] and doc["nodes"] == [{"mesh": 0}]
    mesh, = doc["meshes"]

    def accessor(index, vector=False):
        assert 0 <= index < len(doc["accessors"])
        a = doc["accessors"][index]
        assert 0 <= a["bufferView"] < len(doc["bufferViews"])
        view = doc["bufferViews"][a["bufferView"]]
        assert a["type"] == ("VEC3" if vector else "SCALAR") and view["buffer"] == 0
        assert "sparse" not in a and not a.get("normalized")
        fmt = ({5126: "<fff"} if vector else {5123: "<H", 5125: "<I"})[a["componentType"]]
        start, length = view.get("byteOffset", 0), view["byteLength"]
        assert start >= 0 and start % 4 == 0 and start+length <= buffer["byteLength"]
        assert a.get("byteOffset", 0) == 0 and "byteStride" not in view
        assert length == a["count"]*struct.calcsize(fmt)
        return struct.iter_unpack(fmt, binary[start:start+length])

    groups = defaultdict(list)
    for name, pose in instances:
        groups[tuple(parts[name]["color"])].append((name, pose))
    for prim, (color, copies) in zip(mesh["primitives"], groups.items(), strict=True):
        assert prim.get("mode", 4) == 4 and 0 <= prim["material"] < len(doc["materials"])
        mat = doc["materials"][prim["material"]]["pbrMetallicRoughness"]
        rgb = [v/12.92 if v <= .04045 else ((v+.055)/1.055)**2.4 for v in color]
        close(mat["baseColorFactor"], [*rgb, 1])
        pos = prim["attributes"]["POSITION"]
        positions = list(accessor(pos, True))
        a = doc["accessors"][pos]
        close(bounds(positions), a["min"]+a["max"], 1e-7)
        vertices = [(1000*x, -1000*z, 1000*y) for x, y, z in positions]
        normals = list(accessor(prim["attributes"]["NORMAL"], True))
        assert len(normals) == len(vertices) and all(abs(math.hypot(*v)-1) < 1e-5 for v in normals)
        indices = accessor(prim["indices"])
        for name, pose in copies:
            points, faces = meshes[name]
            expected = [apply(pose, p) for p in points]
            for triangle in faces:
                corners = [next(indices)[0] for _ in triangle]
                for i, j in zip(triangle, corners):
                    assert math.dist(vertices[j], expected[i]) < 5e-5, (name, vertices[j], expected[i])
                if check_normals:
                    # The plate and washer have flat faces and finely tessellated cylinders.
                    a, b, c = (positions[j] for j in corners)
                    x, y, z = (p-q for p, q in zip(b, a))
                    u, v, w = (p-q for p, q in zip(c, a))
                    n = (y*w-z*v, z*u-x*w, x*v-y*u)
                    assert all(math.sumprod(normals[j], n) > .99*math.hypot(*n) for j in corners)
        assert next(indices, None) is None


def verify(archive, wrapper, expected_poses=None, placed_solids=None):
    design = json.loads(archive.read("config.json"))
    m = json.loads(archive.read("manifest.json"))
    assert design == m["configuration"] and design["format_version"] == 1 and design["model_version"] > 0
    assert m["units"] == "mm" and m["angles"] == "XYZ degrees"
    assert m["export"]["units"] == {"step": "mm", "stl": "mm", "3mf": "mm", "glb": "m"}
    assert m["export"]["glb_axes"] == ["x", "z", "-y"]
    assert m["manufacturing"] == {"linear_mm": .025, "angular_rad": .12, "quality": "manufacturing"}
    definitions = {p["id"]: p for p in m["parts"]}
    assert len(definitions) == len(m["parts"]) and all(re.fullmatch("[a-z0-9-]+", n) for n in definitions)
    parts = {k: v for k, v in definitions.items() if not v["reference"]}
    assert parts and {i["part"] for i in m["instances"]} == set(range(len(definitions)))
    components = assembly_components(design, m, expected_poses) if design["model"] == "assembly" else None
    instances = [(m["parts"][i["part"]]["id"],
                  matrix(i["pose"]) if expected_poses is None else expected_poses[i["id"]])
                 for i in m["instances"]]
    assert m["triangles"] == sum(definitions[k]["triangles"] for k, _ in instances)
    printable = [(k, pose) for k, pose in instances if k in parts]
    expected = ["config.json", "manifest.json", "assembly.step", "assembly.glb", "assembly.3mf"]
    expected.extend(f"parts/{k}.{ext}" for k in parts for ext in ("step", "stl", "glb", "3mf"))
    assert sorted(archive.namelist()) == sorted(expected), archive.namelist()

    solids = {k: step(archive, f"parts/{k}.step", 1)[0] for k in parts}
    references = [(k, pose) for k, pose in instances if k not in parts]
    if components:
        checks = {k: component_dimensions(components[k], solid) for k, solid in solids.items()}
    else:
        checks = mechanics(design, solids, printable, references)
    metrics = {k: measure(s) for k, s in solids.items()}
    assembly = step(archive, "assembly.step", len(printable))
    remaining = [(measure(solid), solid) for solid in assembly]
    placed = []
    for name, pose in printable:
        local = metrics[name]
        center = apply(pose, local["centroid_mm"])
        match = min(remaining, key=lambda pair: math.dist(center, pair[0]["centroid_mm"]))
        remaining.remove(match)
        world, solid = match
        close(world["centroid_mm"], center)
        close([world["volume_mm3"]], [local["volume_mm3"]], .001)
        assert world["faces"] == local["faces"]
        if components:
            assert component_dimensions(components[name], solid, pose) == checks[name]
        world["part"] = name
        placed.append(world)
        if placed_solids is not None:
            placed_solids.append(solid)
    corners = [s["bounds_mm"][i:i+3] for s in placed for i in (0, 3)]
    for name, pose in references:
        if components:
            corners.extend(reference_extents(components[name], pose))
        else:
            corners.extend(apply(pose, p) for p in product(*zip(*definitions[name]["bounds"])))
    close(m["bounds"][0]+m["bounds"][1], bounds(corners), m["tessellation"]["linear_mm"]+.001)

    meshes, items, ids = package(archive.read("assembly.3mf"), wrapper)
    assert set(meshes) == set(parts) and [k for k, _ in items] == [k for k, _ in printable]
    if components:
        assert ids == dict(enumerate(parts, 1))
    for record, (k, transform) in zip(m["export"]["build"], items, strict=True):
        assert ids[record["objectid"]] == record["part"] == k
        assert record["triangles"] == len(meshes[k][1])
        close(record["transform"], transform, 1e-8)
    bed = [dict(part=k, bounds_mm=b) for k, _, b in plate(meshes, items, parts)]
    for world, (name, pose) in zip(placed, printable):
        close(bounds([apply(pose, p) for p in meshes[name][0]]), world["bounds_mm"], .03)
    glb(archive.read("assembly.glb"), meshes, printable, parts, check_normals=expected_poses is not None)
    for name, part in parts.items():
        local = metrics[name]
        volume = local["volume_mm3"]
        assert abs(part["volume_mm3"]/volume-1) < 1e-5
        # The manifest's BRepBndLib box can overestimate filleted extents.
        limits = part["bounds"][0]+part["bounds"][1]
        close(limits, local["bounds_mm"], .25)
        delta = max(abs(a-b) for a, b in zip(limits, local["bounds_mm"]))
        prefix = f"parts/{name}."
        single, build, _ = package(archive.read(prefix+"3mf"), wrapper)
        assert single == {name: meshes[name]} and len(build) == 1
        points, faces = single[name]
        close(bounds(points), local["bounds_mm"], .03)
        mesh_vol = mesh_volume(points, faces)
        assert abs(mesh_vol/volume-1) < .001, (name, mesh_vol, volume)
        if m["tessellation"]["quality"] == "manufacturing":
            assert part["triangles"] == len(faces)
        if design["model"] == "enclosure" and name == "lid":
            close(build[0][1][:9], (1, 0, 0, 0, -1, 0, 0, 0, -1))
        _, packed, _ = next(plate(single, build, parts))
        stl_vol = stl(archive.read(prefix+"stl"), packed, faces)
        assert abs(stl_vol/mesh_vol-1) < 1e-5
        glb(archive.read(prefix+"glb"), single, [(name, IDENTITY)], parts)
        local.update(vertices=len(points), triangles=len(faces), mesh_mm3=round(mesh_vol, 6),
                     stl_mm3=round(stl_vol, 6), manifest_bounds_delta_mm=round(delta, 6))
    report = dict(design=design, job_quality=m["tessellation"]["quality"], job_triangles=m["triangles"],
                  parts=metrics, assembly=placed, plate=bed, dimensions=checks,
                  references=sorted(definitions.keys()-parts.keys()), instances=instances,
                  build=[(k, rounded(t)) for k, t in items])
    if components:
        report["export_build"] = m["export"]["build"]
        report["cache"] = m.get("cache")
    return report, {k: mesh[0] for k, mesh in meshes.items()}


def vertex_delta(points, other):
    """Match positions one-to-one, allowing different triangle order and diagonals."""
    tol = 1e-5
    cells = defaultdict(list)

    def cell(p):
        return tuple(math.floor(x/tol) for x in p)

    for q in other:
        cells[cell(q)].append(q)
    largest = 0.
    for p in points:
        x, y, z = cell(p)
        neighbors = product((x, x-1, x+1), (y, y-1, y+1), (z, z-1, z+1))
        for key in neighbors:
            matches = cells.get(key)
            if matches:
                nearest = min(matches, key=lambda q: math.dist(p, q))
                distance = math.dist(p, nearest)
                if distance <= tol:
                    largest = max(largest, distance)
                    matches.remove(nearest)
                    break
        else:
            raise AssertionError(("unmatched manufacturing vertex", p))
    return largest


def compare(a, b, points, other_points):
    assert comparable_design(a["design"]) == comparable_design(b["design"]), "Bundles must describe the same Design"
    for key in ("dimensions", "references", "instances", "build"):
        assert a[key] == b[key], (key, a[key], b[key])
    assert a["parts"].keys() == b["parts"].keys()
    deltas = {}
    for name, local in a["parts"].items():
        other = b["parts"][name]
        for field in ("vertices", "triangles", "faces"):
            assert local[field] == other[field], (name, field, local[field], other[field])
        for field in ("bounds_mm", "centroid_mm"):
            close(local[field], other[field])
        for field in ("volume_mm3", "mesh_mm3", "stl_mm3"):
            close([local[field]], [other[field]], .01)
        deltas[name] = vertex_delta(points[name], other_points[name])
    for field in ("assembly", "plate"):
        for left, right in zip(a[field], b[field], strict=True):
            assert left["part"] == right["part"]
            close(left["bounds_mm"], right["bounds_mm"])
            if field == "assembly":
                close(left["centroid_mm"], right["centroid_mm"])
                close([left["volume_mm3"]], [right["volume_mm3"]], .001)
    return deltas


def main():
    if not __debug__:
        raise SystemExit("Disable Python optimization: verification requires assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path, help="native or worker bundle.zip")
    parser.add_argument("other", type=Path, nargs="?", help="second ZIP for same-Design comparison")
    parser.add_argument("--require-lib3mf", action="store_true", help="fail if lib3mf is unavailable")
    args = parser.parse_args()
    try:
        import lib3mf
    except ModuleNotFoundError as e:
        if args.require_lib3mf or e.name != "lib3mf":
            raise
        wrapper = None
    else:
        wrapper = lib3mf.get_wrapper()
    reports, vertices = [], []
    for path in [args.bundle, args.other]:
        if path:
            data = path.read_bytes()
            with ZipFile(BytesIO(data)) as archive:
                report, points = verify(archive, wrapper)
            report["sha256"] = sha256(data).hexdigest()
            reports.append(report)
            vertices.append(points)
    deltas = compare(*reports, *vertices) if args.other else None
    print(json.dumps(dict(ocp=OCP.__version__,
                          lib3mf=wrapper.GetLibraryVersion() if wrapper else "skipped: not installed",
                          parity="pass" if args.other else "not requested", max_vertex_delta_mm=deltas,
                          bundles=reports), indent=2))


if __name__ == "__main__":
    main()
