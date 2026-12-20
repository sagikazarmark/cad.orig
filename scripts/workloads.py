"""Verify workload artifacts independently and summarize out/workloads/runs.json."""
from collections import Counter
from math import dist, hypot, isclose, isfinite, pi
from pathlib import Path
import json
import struct
import sys

from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepGProp import BRepGProp
from OCP.Bnd import Bnd_Box
from OCP.GeomAbs import GeomAbs_Cylinder
from OCP.GProp import GProp_GProps
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_SOLID, TopAbs_FACE, TopAbs_IN, TopAbs_OUT
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt

if not __debug__:
    raise SystemExit("Assertions required; disable Python optimization")

parts = "--parts" in sys.argv
suite = "workloads-parts" if parts else "workloads"
root = Path("out") / suite
runs = json.loads((Path(f"docs/m0.5/evidence/{suite}.json") if "--summary" in sys.argv
                   else root / "runs.json").read_text())

# Outer dimensions, thickness, then corner radius or pitch/diameter/travel.
enclosures = {"enclosure-small": (60, 40, 22, 2, 5),
              "enclosure-large": (124, 78, 45, 3.5, 9)}
brackets = {"bracket-m4": (48, 28, 24, 3, 32, 4.5, 8),
            "bracket-m6": (96, 54, 42, 6, 64, 6.6, 20)}


def spec(name):
    """Analytic volume, limits and cylindrical surfaces (axis, u, v, radius)."""
    holes = []
    lo = [0, 0, 0]
    if name in enclosures:
        w,d,h,t,r = enclosures[name]
        hi = [w,d,h]
        floor = t*(w*d - (4-pi)*r*r)
        mid_perimeter = 2*(w+d-4*r) + 2*pi*(r-t/2)
        v = floor + mid_perimeter*t*(h-t)
        holes = [("z",x,y,radius) for x in (r,w-r) for y in (r,d-r) for radius in (r,r-t)]
    elif name in brackets:
        w,d,h,t,pitch,diameter,travel = brackets[name]
        hi = [w,d,h]
        r = diameter/2
        flange = w*h*t - 2*pi*r*r*t
        base = w*(d-t)*t - 2*(diameter*travel + pi*r*r)*t
        v = flange + base
        for x in ((w-pitch)/2, (w+pitch)/2):
            holes.append(("y",x,(h+t)/2,r))
            holes += [("z",x,(d+t+sign*travel)/2,r) for sign in (-1,1)]
    elif name.startswith("nuc"):
        w, d, p = (123.6, 117, 90.8) if name == "nuc7" else (125.6, 118, 90.85)
        lo[0] = -w / 2
        hi = [w / 2, d, 10]
        v = 230 * (w - 8) + 80 * d - 20 * pi * 6.85**2
        holes = [("z", x, y, 6.85) for x in (-47.5, 47.5) for y in ((d-p)/2, (d+p)/2)]
    elif name in ("coupon", "assembly"):
        nx, ny = (1, 1) if name == "coupon" else (4, 3)
        hi = [35 * nx - 5, 25 * ny - 5, 6]
        v = nx * ny * (3600 - 54*pi - 10 - 20*(4-pi))
        for i in range(nx):
            for j in range(ny):
                holes += [("z", 15 + i*35, 10 + j*25, 3), ("y", 28 + i*35, 4, 2)]
    elif name in ("rack", "modify"):
        hi = [200, 124, 44]
        v = 4*(200*44 - 120*36 + 140*120 - 8*6*80 + 60*30 - 4*pi*(9+36))
        holes = [("y", x, z, 3) for x in (10,190) for z in (8,36)]
        holes += [("z", x, y, 6) for x in (50,150) for y in (20,108)]
        if name == "modify":
            holes.append(("z", 100, 114, 3))
            v -= 36*pi
    elif name.startswith("vents"):
        hi = [120,120,3]
        nx, ny = {"vents12": (4,3), "vents48": (8,6), "vents100": (10,10)}[name]
        v = 43200 - nx*ny*48*pi
        holes = [("z", 6 + 12*i, 6 + 12*j, 4) for i in range(nx) for j in range(ny)]
    elif name == "bin":
        hi = [126,84,35]
        v = 126*84*35 - 6*40**2*33
    else:
        assert name == "grid"
        hi = [126,84,6]
        v = (126*84 - 6*24**2)*6 - 24*pi*9*3
        holes = [("z", 42*i+x, 42*j+y, 3) for i in range(3) for j in range(2)
                 for x in (5,37) for y in (5,37)]
    return v, lo + hi, holes


def shapes(shape, kind):
    exp = TopExp_Explorer(shape, kind)
    while exp.More():
        yield exp.Current()
        exp.Next()


def check_sections(shape, name, bounds):
    probes = []
    if name in enclosures:
        w,d,h,t,r = enclosures[name]
        probes.append((w/2,d/2,h-.005,False))
        for delta in (-.005,.005):
            wall = t + delta
            material = delta < 0
            probes.extend([(w/2,d/2,wall,material), (wall,d/2,h/2,material),
                           (w-wall,d/2,h/2,material), (w/2,wall,h/2,material),
                           (w/2,d-wall,h/2,material)])
            # Cut across the fillet at 45 degrees on both sides of each radius.
            outer = r-(r+delta)/2**.5
            inner = r-(r-t+delta)/2**.5
            probes.extend([(outer,outer,h/2,material), (inner,inner,h/2,not material)])
    elif name in brackets:
        w,d,h,t,pitch,diameter,travel = brackets[name]
        for delta in (-.005,.005):
            edge = diameter/2 + delta
            probes.extend([(w/2,t+delta,h/2,delta<0), (w/2,d/2,t+delta,delta<0)])
            for x in ((w-pitch)/2, (w+pitch)/2):
                probes.extend([(x+edge,t/2,(h+t)/2,delta>0),
                               (x+edge,(d+t)/2,t/2,delta>0)])
                for sign in (-1,1):
                    end = (d+t)/2 + sign*(travel/2 + edge)
                    probes.append((x,end,t/2,delta>0))
    elif name.startswith("nuc"):
        guide = bounds[3] - 4
        probes = [(0,60,2,False), (0,10,2,True)]
        for side in (-1,1):
            probes.extend([(side*(guide-.005),60,7,False), (side*(guide+.005),60,7,True)])
    elif name in ("rack","modify"):
        probes = [(100,2,7.995,True), (100,2,8.005,False), (100,114,2,name=="rack"),
                  (32,34,18.995,True), (32,34,19.005,False)]
        for i in range(8):
            probes.extend([(65+10*i,60,2,False),(69+10*i,60,2,True)])
    elif name == "bin":
        probes = [(21,21,1.995,True), (21,21,2.005,False), (42,21,30,True),
                  (41-.005,21,30,False), (41+.005,21,30,True)]
    elif name == "grid":
        probes = [(21,21,1,False), (5,5,2.995,True), (5,5,3.005,False)]
    elif name == "coupon":
        probes = [(.5,10,5.495,True), (.5,10,5.505,False), (15,10,3,False)]
    if probes:
        classifier = BRepClass3d_SolidClassifier(shape)
        for x,y,z,inside in probes:
            classifier.Perform(gp_Pnt(x,y,z), 1e-6)
            assert classifier.State() == (TopAbs_IN if inside else TopAbs_OUT), (name,x,y,z)


def check_step(path, row, volume, bounds, holes):
    reader = STEPControl_Reader()
    reader.ReadFile(str(path))
    assert reader.TransferRoots()
    shape = reader.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid()
    n = len(list(shapes(shape, TopAbs_SOLID)))
    assert n == row["solids"] == (12 if row["name"] == "assembly" else 1)
    box = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, box)
    actual = box.CornerMin().Coord() + box.CornerMax().Coord()
    assert dist(actual, bounds) < .01, actual
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    assert abs(props.Mass()-volume) < .01, (props.Mass(), volume)
    remaining = holes.copy()
    for face in shapes(shape, TopAbs_FACE):
        surface = BRepAdaptor_Surface(TopoDS.Face(face))
        if surface.GetType() != GeomAbs_Cylinder:
            continue
        cylinder = surface.Cylinder()
        direction = cylinder.Axis().Direction()
        x, y, z = cylinder.Location().Coord()
        if abs(direction.Z()) > .999999:
            axis, uv = "z", (x,y)
        else:
            assert abs(direction.Y()) > .999999
            axis, uv = "y", (x,z)
        key = next((h for h in remaining if h[0] == axis and
                    dist(h[1:], (*uv, cylinder.Radius())) < .01), None)
        assert key, (axis, uv, cylinder.Radius())
        remaining.remove(key)
    assert not remaining, remaining
    check_sections(shape, row["name"], bounds)
    return props.Mass()


def limits(points):
    return [fn(axis) for fn in (min, max) for axis in zip(*points)]


def check_stl(path, row, volume, bounds):
    data = path.read_bytes()
    n, = struct.unpack_from("<I", data, 80)
    assert n == row["triangles"] and len(data) == 84 + 50*n
    edges = Counter()
    signed = 0.
    points = []
    for tri in struct.iter_unpack("<12fH", data[84:]):
        a, b, c = tri[3:6], tri[6:9], tri[9:12]
        points.extend((a,b,c))
        u, v = ([x-y for x,y in zip(p,a)] for p in (b,c))
        cross = [u[i-2]*v[i-1] - u[i-1]*v[i-2] for i in range(3)]
        assert hypot(*cross) > 1e-10
        signed += sum(x*y for x,y in zip(a,cross))/6
        p, q, r = (tuple(round(x,5) for x in point) for point in (a,b,c))
        edges.update([(p,q), (q,r), (r,p)])
    assert all(a != b and count == edges[b,a] == 1 for (a,b),count in edges.items())
    assert dist(limits(points), bounds) < .05
    error = signed / volume - 1
    assert abs(error) < {"draft":.01, "normal":.001, "fine":.001}[row["quality"]], error
    return signed


def check_glb(path, bounds):
    data = path.read_bytes()
    magic, version, size, j, kind = struct.unpack_from("<4sIII4s",data)
    assert (magic,version,size,kind) == (b"glTF",2,len(data),b"JSON")
    doc = json.loads(data[20:20+j])
    assert doc["nodes"] == [{"mesh":0}]
    points = []
    for prim in doc["meshes"][0]["primitives"]:
        if prim.get("mode",4) != 4:
            continue
        a = doc["accessors"][prim["attributes"]["POSITION"]]
        view = doc["bufferViews"][a["bufferView"]]
        assert (a["type"],a["componentType"]) == ("VEC3",5126)
        start = 28+j+view.get("byteOffset",0)+a.get("byteOffset",0)
        for i in range(a["count"]):
            x,y,z = struct.unpack_from("<3f",data,start+i*view.get("byteStride",12))
            points.append((1000*x,-1000*z,1000*y))
    assert dist(limits(points),bounds) < .05


def verify():
    checks = []
    if "--fixtures" in sys.argv:
        for name in ("nuc7","nuc8"):
            path = Path("M0-rust-cad-dioxus/fixtures/nuc-v2") / f"{name.upper()}-v2-gauge.step"
            print("Reference", name, check_step(path, dict(name=name,solids=1), *spec(name)))
    for target in ("native","wasm"):
        rows = runs[target]
        assert len(rows) == len(runs["requests"])
        for i, row in enumerate(rows):
            if i < 3:
                errors = ("wall","slots","pitch") if parts else ("gap","got 2","tessellation")
                assert errors[i] in row["error"]
                continue
            assert [row["name"],row["quality"],row["strategy"]] == runs["requests"][i]
            volume, bounds, holes = spec(row["name"])
            assert abs(row["volume_mm3"] - volume) < .01
            assert dist(sum(row["bounds_mm"], []), bounds) < .05
            assert row["segments"] > 0
            for ext in ("step", "stl", "glb"):
                p = root / target / f"{i}.{ext}"
                assert p.stat().st_size == row["bytes"][ext]
            path = root / target / str(i)
            try:
                step = check_step(path.with_suffix(".step"), row, volume, bounds, holes)
                stl = check_stl(path.with_suffix(".stl"), row, volume, bounds)
                check_glb(path.with_suffix(".glb"), bounds)
            except Exception:
                print(path, row, file=sys.stderr)
                raise
            checks.append(dict(target=target,index=i,expected_mm3=volume,step_mm3=step,
                               stl_mm3=stl,stl_percent=100*(stl/volume-1),cylinders=len(holes)))
    (root / "checks.json").write_text(json.dumps(checks,indent=2)+"\n")
    print(f"Checked {len(checks)} STEP/STL/GLB sets")


def check_timings():
    phases = ("solid", "mesh", "packet", "step", "stl", "glb")
    for target in ("native", "wasm"):
        assert len(runs[target]) == len(runs["requests"])
        for i, row in enumerate(runs[target]):
            if "error" in row:
                assert i < runs["warmup"], (target, i, row["error"])
                continue
            ms = row["ms"]
            assert all(isfinite(ms[k]) and ms[k] >= 0 for k in (*phases, "total")), (target, i)
            assert isclose(sum(ms[k] for k in phases), ms["total"], abs_tol=1e-6), (target, i)
            # Archived M0.5 rows predate the raw readings.
            if "stamps_ms" in row:
                stamps = row["stamps_ms"]
                assert len(stamps) == len(phases) + 1 and all(map(isfinite, stamps))
                for k, a, b in zip(phases, stamps, stamps[1:]):
                    assert b >= a and isclose(b-a, ms[k], abs_tol=1e-6), (target, i, k)
                assert isclose(stamps[-1]-stamps[0], ms["total"], abs_tol=1e-6), (target, i)


def summary():
    print("|Request|Triangles|Native row: solid / mesh / total ms|WASM row: solid / mesh / total ms|")
    print("|---|---:|---:|---:|")
    requests = runs["requests"][runs["warmup"]:]
    for request in dict.fromkeys(map(tuple,requests)):
        cells = []
        for target in ("native","wasm"):
            rows = [(i, r) for i,r in enumerate(runs[target]) if i >= runs["warmup"]
                    and tuple(runs["requests"][i]) == request]
            assert len(rows) == 3
            # Component medians can come from different samples and exceed the median total.
            index, row = sorted(rows, key=lambda pair: pair[1]["ms"]["total"])[1]
            cells.append(f"{index}: " + " / ".join(f"{row['ms'][k]:.1f}" for k in ("solid","mesh","total")))
        print("|"+"|".join([" ".join(request),str(row["triangles"]),*cells])+"|")
    print("\nEach target shows one zero-based row with the median total. Total includes packet and exports.")


check_timings()
if "--summary" not in sys.argv:
    verify()
summary()
