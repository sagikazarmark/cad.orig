"""Verify a fresh CLI export against an independently resolved assembly v2 source."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
from zipfile import ZipFile

import lib3mf
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.GeomAbs import GeomAbs_Circle
from OCP.TopAbs import TopAbs_EDGE

import verify1 as v


def anchors(component):
    p = component["parameters"]
    h = p["thickness"]
    if component["model"] == "plate":
        return {"left_hole": (-p["spacing"]/2, 0, h), "right_hole": (p["spacing"]/2, 0, h)}
    assert component["model"] == "washer"
    return {"bottom_center": (0, 0, 0), "top_center": (0, 0, h)}


def resolve(instances, components):
    """Store the three transformed basis vectors, then the origin. No Euler decomposition."""
    world, levels = {}, {}

    def visit(key, path):
        if key in world:
            return world[key]
        assert key not in path, (*path, key)
        item = instances[key]
        local = v.matrix(item)
        link = item.get("attachment")
        if link is None:
            world[key], levels[key] = local, 1
        else:
            parent = link["parent"]
            pose = visit(parent, (*path, key))
            levels[key] = levels[parent]+1
            # The anchor frames are translations in their respective part frames.
            a = anchors(components[parent])[link["parent_anchor"]]
            b = anchors(components[key])[link["child_anchor"]]
            offset = v.apply(local, tuple(-x for x in b))
            origin = v.apply(pose, tuple(x+y for x, y in zip(a, offset)))
            rotation = pose[:9] + (0, 0, 0)
            basis = [v.apply(rotation, local[i:i+3]) for i in (0, 3, 6)]
            world[key] = (*basis[0], *basis[1], *basis[2], *origin)
        return world[key]

    for key in instances:
        visit(key, ())
    return world, levels


def cylinders(solid):
    """Recover the actual axes and rim centres directly from world-space STEP faces."""
    for face in v.shapes(solid, v.TopAbs_FACE):
        surface = v.BRepAdaptor_Surface(v.TopoDS.Face(face))
        if surface.GetType() != v.GeomAbs_Cylinder:
            continue
        c = surface.Cylinder()
        rims = []
        for edge in v.shapes(face, TopAbs_EDGE):
            curve = BRepAdaptor_Curve(v.TopoDS.Edge(edge))
            if curve.GetType() == GeomAbs_Circle:
                rims.append(curve.Circle().Location().Coord())
        assert len(rims) == 2, rims
        yield c.Radius(), c.Axis().Direction().Coord(), rims


def axes(solid, component, pose):
    p = component["parameters"]
    h, r = p["thickness"], p["bore"]/2
    if component["model"] == "plate":
        expected = [(name, x, r) for name, (x, _, _) in anchors(component).items()]
    else:
        expected = [("bore", 0, r), ("outside", 0, p["outside_diameter"]/2)]
    remaining = list(cylinders(solid))
    result = {}
    for name, x, radius in expected:
        bottom, top = (v.apply(pose, (x, 0, z)) for z in (0, h))
        match = min(remaining, key=lambda c: abs(c[0]-radius)+min(math.dist(top, m) for m in c[2]))
        remaining.remove(match)
        actual, axis, rims = match
        # STEP cylinder axes are lines. Report each direction towards local +Z.
        if math.sumprod(axis, pose[6:9]) < 0:
            axis = tuple(-d for d in axis)
        low, high = sorted(rims, key=lambda point: math.sumprod(point, axis))
        v.close([actual], [radius])
        v.close(axis, pose[6:9], 1e-8)
        v.close(low, bottom)
        v.close(high, top)
        result[name] = dict(radius_mm=actual, axis=axis, bottom_mm=low, top_mm=high)
    assert not remaining
    return result


def joint_gap(parent, child):
    v.close([parent["radius_mm"]], [child["radius_mm"]])
    v.close(parent["axis"], child["axis"], 1e-8)
    gap = math.dist(parent["top_mm"], child["bottom_mm"])
    assert gap < 1e-5, (parent, child, gap)
    return gap


def check_joints(case, instances, components, world, features):
    if case == "chain":
        # Hand calculation: +Z goes to +X, and the final plate's +X goes to +Z.
        # Its right hole starts 24 mm above the plate origin in world Z.
        v.close(world["cap"], (0, 0, 1, 0, -1, 0, 1, 0, 0, 18, -4, 6))
        lower, upper = features["lower"]["bore"], features["upper"]["bore"]
        return dict(lower=joint_gap(features["base"]["left_hole"], lower),
                    upper=joint_gap(lower, upper), cap=joint_gap(upper, features["cap"]["right_hole"]))
    pitch, thickness = {"attached": (48, 4), "edited": (52, 6)}[case]
    plate = components["base"]["parameters"]
    assert (plate["spacing"], plate["thickness"]) == (pitch, thickness)
    assert set(features) == {"base", "spacer-left", "spacer-right"}
    assert instances["keepout"]["definition"] == "clearance"
    if case == "edited":
        assert instances["base"]["rotation"] == [23, -37, 41]
        assert instances["base"]["translation"] == [3, -4, 7]
    gaps = {}
    for side in ("left", "right"):
        key, anchor = f"spacer-{side}", f"{side}_hole"
        assert instances[key]["definition"] == "spacer"
        assert instances[key]["attachment"] == dict(parent="base", parent_anchor=anchor,
                                                    child_anchor="bottom_center")
        gaps[key] = joint_gap(features["base"][anchor], features[key]["bore"])
    return gaps


def reject_half_turn(solid, component, pose):
    # A local half-turn swaps the two equal bores. Only the notch reveals the error.
    wrong = tuple(-x for x in pose[:6]) + pose[6:]
    axes(solid, component, wrong)
    try:
        v.component_dimensions(component, solid, wrong)
    except AssertionError as error:
        assert str(error) == "missing +X,+Y notch wall", error
    else:
        raise AssertionError("incorrect plate orientation accepted")


def check_print(archive, data, definitions):
    """Match the combined CLI STL, copy by copy, to the independently checked 3MF bed."""
    meshes, items, _ = v.package(archive.read("assembly.3mf"), None)
    for name in meshes:
        component = definitions[name]["component"]
        if component["model"] == "plate":
            # Check orientation of the source mesh too: GLB and STL both use it.
            p = component["parameters"]
            for h in (0, p["thickness"]):
                corner = (p["width"]/2-9, p["depth"]/2-5, h)
                assert min(math.dist(corner, point) for point in meshes[name][0]) < 1e-5
    count, = struct.unpack_from("<I", data, 80)
    assert len(data) == 84+50*count
    start = 84
    copies = []
    parts = {p["id"]: p for p in json.loads(archive.read("manifest.json"))["parts"]}
    for name, points, _ in v.plate(meshes, items, parts):
        faces = meshes[name][1]
        end = start+50*len(faces)
        single = data[:80]+struct.pack("<I", len(faces))+data[start:end]
        volume = v.stl(single, points, faces)
        copies.append(dict(part=name, triangles=len(faces), volume_mm3=volume))
        start = end
    assert start == len(data), "extra or missing STL triangles"
    return copies


def verify(case, design, bundle, wrapper, stl=None):
    assert design["model"] == "assembly" and design["model_version"] == 2
    doc = design["parameters"]
    definitions = {d["id"]: d for d in doc["definitions"]}
    instances = {i["id"]: i for i in doc["instances"]}
    components = {k: definitions[i["definition"]]["component"] for k, i in instances.items()}
    world, levels = resolve(instances, components)
    if case == "chain":
        assert levels == dict(base=1, lower=2, upper=3, cap=4), levels
    with ZipFile(bundle) as archive:
        assert json.loads(archive.read("config.json")) == design, "export changed the saved design"
        solids = []
        report, vertices = v.verify(archive, wrapper, expected_poses=world, placed_solids=solids)
        if stl is not None:
            assert report["job_quality"] == "manufacturing"
            assert report["cache"]["solid_hits"] == 0
            assert report["cache"]["solid_builds"] == len(definitions)
            report["combined_stl"] = check_print(archive, stl, definitions)
            report["stl_sha256"] = sha256(stl).hexdigest()
        printable = [k for k, i in instances.items() if not definitions[i["definition"]]["reference"]]
        features, rejected = {}, []
        for key, solid in zip(printable, solids, strict=True):
            features[key] = axes(solid, components[key], world[key])
            if components[key]["model"] == "plate":
                reject_half_turn(solid, components[key], world[key])
                rejected.append(key)
        if case == "chain":
            assert rejected == ["base", "cap"]
        else:
            assert report["references"] == ["clearance"] and rejected == ["base"]
        report["joint_gap_mm"] = check_joints(case, instances, components, world, features)
    report.update(case=case, levels=levels, step_cylinders=features, half_turn_rejected=rejected,
                  sha256=sha256(bundle.read_bytes()).hexdigest())
    return report, vertices


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Disable Python optimization: verification requires assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=["attached", "chain", "edited"])
    parser.add_argument("design", type=Path)
    parser.add_argument("directory", type=Path, help="cad generate --format zip,stl output")
    parser.add_argument("worker", type=Path, nargs="?", help="matching Studio ZIP")
    args = parser.parse_args()
    wrapper = lib3mf.get_wrapper()
    design = json.loads(args.design.read_text())
    native, vertices = verify(args.case, design, args.directory / "bundle.zip", wrapper,
                              (args.directory / "assembly.stl").read_bytes())
    result = dict(ocp=v.OCP.__version__, lib3mf=wrapper.GetLibraryVersion(),
                  parity="not requested", bundles=[native])
    if args.worker:
        worker, other = verify(args.case, design, args.worker, wrapper)
        assert worker["job_quality"] == "preview", "expected a Studio preview job"
        if args.case == "edited":
            assert worker["cache"]["solid_builds"] == 0 and worker["cache"]["mesh_hits"] == 3
        result["max_vertex_delta_mm"] = v.compare(native, worker, vertices, other)
        result["bundles"].append(worker)
        result["parity"] = "pass"
    print(json.dumps(result, indent=2, allow_nan=False))
