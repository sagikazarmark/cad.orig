"""Use the existing independent OCP and oriented mesh readers, never Rust metadata."""
import json
import math
import struct
import sys
from itertools import product
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
sys.path.insert(0, "../../scripts")
import verify1 as v

if not __debug__:
    raise RuntimeError("Enable assertions")


def spec(name, inset=8, reflected=False):
    family, edit, root = name.split("-")
    if family in ("plate", "fillet"):
        w = 100 if edit == "start" else 120
        r = 2.25 if edit in ("start", "width") else 3
        corners = [(a*(w/2-4), b*26, 4) for a,b in product([-1,1],repeat=2)]
        holes = [] if edit == "suppress" else [
            (a*(w/2-inset), b*(30-inset), r) for a,b in product([-1,1], repeat=2)]
        return w, 60, corners, holes
    if family == "key":
        return 24, 40, [], [(5 if reflected else -5, 11 if edit=="start" else 10, 2.5)]
    assert family == "pair"
    return 32, 20, [], [(3,1,3 if root=="right" else 2 if edit=="start" else 2.5)]


class Directory:
    def __init__(self, path):
        self.path = path

    def read(self, file):
        return (self.path/file).read_bytes()


def fit(points):
    """Three widely separated points, also for the 90° outside arcs."""
    a,b = max(((u,v) for u in points for v in points), key=lambda t:math.dist(*t))
    c = max(points, key=lambda p:min(math.dist(p,a),math.dist(p,b)))
    x,y = b[0]-a[0], b[1]-a[1]
    u,v = c[0]-a[0], c[1]-a[1]
    p,q = x*x+y*y,u*u+v*v
    det = 2*(x*v-y*u)
    centre = (a[0]+(p*v-q*y)/det, a[1]+(x*q-u*p)/det)
    return (*centre, math.dist(a,centre))


def inspect(source, name, expected, stl):
    w,d,corners,holes = expected
    volume = (w*d - (4-math.pi)*16*(len(corners)/4) - sum(math.pi*r*r for x,y,r in holes))*5
    bounds = (-w/2,-d/2,0,w/2,d/2,5)
    if not stl:
        solid, = v.step(source, name+".step", 1)
        m = v.measure(solid)
        v.close(m["bounds_mm"], bounds, 1e-4)
        planes, cyl = v.surfaces(solid)
        for face in v.shapes(solid,v.TopAbs_FACE):
            s=v.BRepAdaptor_Surface(v.TopoDS.Face(face))
            if s.GetType()==v.GeomAbs_Cylinder:
                v.close(tuple(map(abs,s.Cylinder().Axis().Direction().Coord())), (0,0,1), 1e-6)
        actual=list(cyl["z"])
        for c in corners+holes:
            matches=[t for t in actual if max(abs(x-y) for x,y in zip(t,(*c,0,5)))<=1e-4]
            assert len(matches)==1,(name,c,actual)
            actual.remove(matches[0])
        assert not actual and len(planes)==6
        assert abs(volume-m["volume_mm3"])<.001
        return dict(**m, cylinders=sorted(cyl["z"]), expected=round(volume,6))
    data=source.read(name+".stl")
    vertices={}
    faces=[]
    for rec in struct.iter_unpack("<12fH",memoryview(data)[84:]):
        faces.append(tuple(vertices.setdefault(rec[i:i+3],len(vertices)) for i in (3,6,9)))
    measured=v.stl(data,list(vertices),faces)
    v.close(v.bounds(vertices),bounds,.05)
    assert abs(measured/volume-1)<.002
    max_error=0
    for z in (0,5):
        for x,y,r in corners+holes:
            ring=[(a,b) for a,b,h in vertices if abs(h-z)<1e-5 and abs(math.hypot(a-x,b-y)-r)<.025
                  and ((x,y,r) in holes or ((a-x)*x>=-1e-5 and (b-y)*y>=-1e-5))]
            assert len(ring)>16,(name,x,y,z,len(ring))
            angles=sorted(math.atan2(b-y,a-x) for a,b in ring)
            gaps=[b-a for a,b in zip(angles,angles[1:]+[angles[0]+2*math.pi])]
            span=2*math.pi-max(gaps)
            assert (span>6.1 if (x,y,r) in holes else abs(span-math.pi/2)<.01),(name,x,y,z,span)
            cx,cy,radius=fit(ring)
            max_error=max(max_error,abs(cx-x),abs(cy-y),2*abs(radius-r))
            assert max_error<.05
    return dict(triangles=len(faces), mesh_mm3=round(measured,6), max_ring_error=round(max_error,7))


def main():
    root=Path("results")
    report={"OCP":v.OCP.__version__}
    for platform in ("native","wasm"):
        src=Directory(root/platform)
        names=sorted(p.stem for p in src.path.glob("*.step"))
        assert len(names)==16
        checked={}
        for name in names:
            checked[name]={**inspect(src,name,spec(name),False),**inspect(src,name,spec(name),True)}
        negatives=[]
        for tag,name,expected in [
                ("inset","plate-start-cut",spec("plate-start-cut",inset=7)),
                ("stale","plate-width-cut",spec("plate-diameter-cut")),
                ("mirror","key-start-key",spec("key-start-key",reflected=True)),
                ("offset","key-offset-key",spec("key-start-key"))]:
            for stl in (False,True):
                try:
                    inspect(src,name,expected,stl)
                except AssertionError:
                    negatives.append(tag+(".stl" if stl else ".step"))
                else:
                    raise AssertionError(tag)
        report[platform]=dict(checked=checked,rejected=negatives)
        print(platform,len(checked),"pairs passed; rejected",negatives)
    (root/"geometry.json").write_text(json.dumps(report,indent=1)+"\n")
    with ZipFile(root/"geometry.zip","w",ZIP_DEFLATED) as z:
        for platform in ("native","wasm"):
            for file in sorted((root/platform).iterdir()):
                if file.suffix in (".step",".stl") and file.stem in report[platform]["checked"]:
                    z.writestr(str(file.relative_to(root)),file.read_bytes())


if __name__=="__main__":
    main()
