"""Independent Stu142 dimension gauges and readers for trusted local bundles."""
import json
from itertools import combinations
from math import hypot
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile
import lib3mf
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire, BRepBuilderAPI_MakeEdge, BRepBuilderAPI_Transform
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
from OCP.GC import GC_MakeArcOfCircle
from OCP.gp import gp_Dir, gp_Lin, gp_Pnt, gp_Vec, gp_Trsf
from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
from OCP.TopAbs import TopAbs_IN, TopAbs_OUT, TopAbs_SOLID
from verify1 import box, close, glb, matrix, measure, mesh_volume, package, plate, shapes, step, stl

if not __debug__:
    raise SystemExit("Require assertions")
wrapper=lib3mf.get_wrapper()

def gauge(levels):
    """Drawing dimensions (height, full width, corner radius), mm."""
    loft=BRepOffsetAPI_ThruSections(True,True)
    for z,width,r in levels:
        c=width/2-r
        w=BRepBuilderAPI_MakeWire()
        for u,v in [(1,1),(-1,1),(-1,-1),(1,-1)]:
            x,y=u*c,v*c
            a,b=(u,0) if u==v else (0,v)
            p=gp_Pnt(x+a*r,y+b*r,z)
            q=gp_Pnt(x-b*r,y+a*r,z)
            m=gp_Pnt(x+u*r/hypot(1,1),y+v*r/hypot(1,1),z)
            w.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(p,m,q).Value()).Edge())
            w.Add(BRepBuilderAPI_MakeEdge(q,gp_Pnt(q.X()-2*c*a,q.Y()-2*c*b,z)).Edge())
        loft.AddWire(w.Wire())
    loft.Build()
    assert loft.IsDone() and BRepCheck_Analyzer(loft.Shape()).IsValid()
    return loft.Shape()

def shift(s,x,y,z):
    t=gp_Trsf()
    t.SetTranslation(gp_Vec(x,y,z))
    return BRepBuilderAPI_Transform(s,t,True).Shape()

def common(a,b):
    test=BRepAlgoAPI_Common(a,b)
    assert test.IsDone()
    return sum(measure(s)["volume_mm3"] for s in shapes(test.Shape(),TopAbs_SOLID))

def fit(bin1,base):
    # S baseplate_profile: add a floor and a surround outside the socket.
    recess=gauge([(0,36.3,1.15),(.7,37.7,1.85),(2.5,37.7,1.85),(4.65,42,4)])
    ref=BRepAlgoAPI_Cut(BRepPrimAPI_MakeBox(gp_Pnt(-24,-24,-1),48,48,5.65).Shape(),recess).Shape()
    assert BRepCheck_Analyzer(ref).IsValid()
    foot=[(0,35.6,.8),(.8,37.2,1.6),(2.6,37.2,1.6),(4.75,41.5,3.75)]
    small=gauge(foot)
    large=gauge([(z,w+1,r+.5) for z,w,r in foot])
    results={}
    for name,a,b in [("S_plate",ref,bin1),("S_bin",base,shift(small,21,21,2)),
                     ("stack",bin1,shift(bin1,0,0,21)),("S_stack",bin1,shift(small,0,0,21))]:
        gap=BRepExtrema_DistShapeShape(a,b).Value()
        volume=common(a,b)
        wrong=common(a,shift(b,.6,0,0))
        assert gap<=.001 and volume<=.001 and wrong>.001,(name,gap,volume,wrong)
        results[name]=[gap,volume,wrong]
    results["oversized_mm3"]=common(base,shift(large,21,21,2))
    assert results["oversized_mm3"]>.001
    return results

def probe(s,inside,x,y,z):
    state=BRepClass3d_SolidClassifier(s,gp_Pnt(x,y,z),1e-6).State()
    assert state==(TopAbs_IN if inside else TopAbs_OUT),(inside,x,y,z,state)

def section(s,origin,axis,expected):
    """Intersect the actual trimmed faces. Require all listed stations."""
    ray=IntCurvesFace_ShapeIntersector()
    ray.Load(s,1e-7)
    ray.Perform(gp_Lin(gp_Pnt(*origin),gp_Dir(*axis)),0,max(expected)+1)
    assert ray.IsDone()
    hits=[ray.WParameter(i) for i in range(1,ray.NbPnt()+1)]
    for target in expected:
        assert any(abs(h-target)<=.01 for h in hits),(origin,axis,target,hits)

def check(path):
    with ZipFile(path) as z:
        assert all(b"M5_PRIVATE" not in z.read(n) for n in z.namelist())
        names=["plate","bin-1","bin-2","bin-3","bin-3"]
        world=step(z,"assembly.step",5)
        # step() also intersects all ten pairs. Measure clearances even
        # when bounding boxes happen to overlap (e.g. bin feet and plate).
        seated=[BRepExtrema_DistShapeShape(world[0],s).Value() for s in world[1:]]
        gaps=[BRepExtrema_DistShapeShape(a,b).Value() for a,b in combinations(world[1:],2)]
        assert max(seated)<=.001 and abs(min(gaps)-.5)<=.001,(seated,gaps)
        for s,b in zip(world,[(0,0,0,126,84,6.25),(.25,.25,2,83.75,41.75,26.8),
                            (84.25,.25,2,125.75,83.75,26.8),(.25,42.25,2,41.75,83.75,26.8),
                            (42.25,42.25,2,83.75,83.75,26.8)]):
            close(box(s),b,.01)
        manifest=json.loads(z.read("manifest.json"))
        assert manifest["configuration"]==json.loads(Path("examples/gridfinity-layout.json").read_text())
        assert manifest["configuration"]==json.loads(z.read("config.json"))
        parts={p["id"]:p for p in manifest["parts"]}
        assert [o["id"] for o in manifest["instances"]]==["plate","a","b","c","d"]
        qty=json.loads(z.read("bom.json"))
        assert qty==json.loads(Path("examples/gridfinity-bom.json").read_text())
        assert manifest["gridfinity"]==qty and "prototype_parts" not in manifest
        assert z.read("bom.txt").decode()==manifest["bom_text"]
        assert "prototype" not in manifest["formats"]
        local={key:step(z,f"parts/{key}.step",1)[0] for key in parts}
        base=local["plate"]
        for x in [21,63,105]:
            for y in [21,63]:
                section(base,(x,y,-1),(0,0,1),[1,3])
                for height,a in [(.2,18.35),(1,18.85),(3,19.35),(4.2,20.55)]:
                    section(base,(x,y,height+2),(1,0,0),[a])
                    section(base,(x+17,y+17,height+2),(1,1,0),[a-17])
                    for delta in [-.02,.02]:
                        probe(base,delta>0,x+a+delta,y,height+2)
                probe(base,True,x,y,1.98)
                probe(base,False,x,y,2.02)
        for name,cx,cy in [("bin-1",21,0),("bin-2",0,21),("bin-3",0,0)]:
            s=local[name]
            section(s,(cx,cy,-1),(0,0,1),[1,8])
            section(s,(0,0,12),(1,0,0),[cx+19.55,cx+20.75])
            section(s,(0,0,22),(1,0,0),[cx+18.85,cx+20.75])
            section(s,(cx+18,cy,20),(0,0,1),[1])
            section(s,(cx+20.5,cy,20),(0,0,1),[4.8])
            for side in (-1,1):
                for height,a in [(.2,18),(1,18.6),(3,19),(4.7,20.7)]:
                    section(s,(side*cx,side*cy,height),(side,0,0),[a])
                    section(s,(side*(cx+17),side*(cy+17),height),(side,side,0),[a-17])
                    for delta in [-.02,.02]:
                        probe(s,delta<0,side*(cx+a+delta),side*cy,height)
            for delta in [-.02,.02]:
                probe(s,delta<0,0,0,7+delta)
                probe(s,delta>0,cx+19.55+delta,0,12)
                probe(s,delta>0,cx+18.85+delta,0,22)
        meshes,items,_=package(z.read("assembly.3mf"),wrapper)
        positions=[[0,0,0],[42,21,2],[105,42,2],[21,63,2],[63,63,2]]
        copies=[(name,matrix({"rotation":[0]*3,"translation":xyz})) for name,xyz in zip(names,positions)]
        glb(z.read("assembly.glb"),meshes,copies,parts,check_normals=True)
        assert [i[0] for i in items]==names
        row=list(plate(meshes,items,parts))
        close(row[-1][2],(312.5,0,0,354,41.5,24.8),.1)
        beds={}
        for key,(pts,faces) in meshes.items():
            assert abs(mesh_volume(pts,faces)/measure(local[key])["volume_mm3"]-1)<.002
            single,items,_=package(z.read(f"parts/{key}.3mf"),wrapper)
            assert single=={key:(pts,faces)}
            glb(z.read(f"parts/{key}.glb"),single,[(key,copies[0][1])],parts,check_normals=True)
            (_,points,b),=plate(single,items,parts)
            close(items[0][1][:9],(1,0,0,0,1,0,0,0,1))
            stl(z.read(f"parts/{key}.stl"),points,faces)
            size=next(row["dimensions_mm"] for row in qty["bom"] if row["part"]==key)
            close(b,(0,0,0,*size),.1)
            assert max(b)<=256
            beds[key]=b
        with TemporaryDirectory() as tmp:
            file=Path(tmp)/"part.3mf"
            for key in parts:
                file.write_bytes(z.read(f"parts/{key}.3mf"))
                report=subprocess.check_output(["prusa-slicer","--datadir",tmp,"--info",file],text=True)
                assert "manifold = yes" in report,report
        return dict(bounds=[box(s) for s in world],bed=beds,slicer_manifold=len(parts),
                    seat_mm=seated,bin_gaps_mm=gaps,print_row_mm=row[-1][2][3],
                    volumes={k:measure(s)["volume_mm3"] for k,s in local.items()},fit=fit(local["bin-3"],base))

def extra(root):
    with ZipFile(root/"divided/bundle.zip") as z:
        s,=step(z,"assembly.step",1)
        for x in [-10,10]:
            section(s,(-10,x,10),(1,0,0),[9.4,10.6])
            section(s,(x,-10,10),(0,1,0),[9.4,10.6])
            for y in [-10,10]:
                probe(s,False,x,y,10)
                probe(s,True,x,y,6.98)
                probe(s,False,x,y,7.02)
            for offset in [-.62,-.58,0,.58,.62]:
                probe(s,abs(offset)<.6,x,offset,10)
                probe(s,abs(offset)<.6,offset,x,10)
        probe(s,True,0,0,17.98)
        probe(s,False,0,0,18.02)
        meshes,_,_=package(z.read("assembly.3mf"),wrapper)
        assert abs(mesh_volume(*meshes["bin"])/measure(s)["volume_mm3"]-1)<.002
    with ZipFile(root/"turned/bundle.zip") as z:
        _,turned=step(z,"assembly.step",2)
        close(box(turned),(.25,.25,2,41.75,83.75,26.8),.01)
        meshes,items,_=package(z.read("assembly.3mf"),wrapper)
        parts={p["id"]:p for p in json.loads(z.read("manifest.json"))["parts"]}
        close(list(plate(meshes,items,parts))[-1][2],(131,0,0,214.5,41.5,24.8),.1)
    with ZipFile(root/"worker.zip") as z:
        assert package((root/"single.3mf").read_bytes(),wrapper)[:2]==package(z.read("parts/bin-3.3mf"),wrapper)[:2]
    assert b"M5_PRIVATE" in (root/"backup.json").read_bytes()

if __name__=="__main__":
    root=Path(sys.argv[1])
    extra(root)
    native=check(root/"native/bundle.zip")
    worker=check(root/"worker.zip")
    for k in native["volumes"]:
        assert abs(native["volumes"][k]-worker["volumes"][k])<.001
    (root/"geometry.json").write_text(json.dumps(dict(native=native,worker=worker),indent=2)+"\n")
    print("OCP, GLB, STL, lib3mf, slicer --info, fit, turned and divided controls passed")
