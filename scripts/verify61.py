"""Independent analytic expectations, with M1 OCP and strict Core readers."""
import json, math, sys
from itertools import product
from pathlib import Path
from zipfile import ZipFile
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.TopAbs import TopAbs_IN, TopAbs_OUT, TopAbs_SHELL
import lib3mf
import verify1 as v

root=Path(sys.argv[1])
wrapper=lib3mf.get_wrapper()
pi=math.pi

def spec(name):
    probes=[]
    axes=[]
    if name in ("case","wider","walls"):
        w,t=(80 if name=="case" else 90),(3 if name=="walls" else 2)
        b=(-w/2,-25,0,w/2,25,30)
        volume=w*50*30-(w-2*t)*(50-2*t)*27
        probes=[((0,0,z),z<3) for z in (0.001,2.999,3.001,29.999)]
        for z,sign,delta in product((3.1,15,29.999),(-1,1),(-.001,.001)):
            probes.extend([(((w/2-t+delta)*sign,0,z),delta>0),((0,(25-t+delta)*sign,z),delta>0)])
    elif name in ("bracket","larger","moved"):
        b=(0,0,0,60,40,40)
        r=2.5 if name=="bracket" else 3
        x=42 if name=="moved" else 45
        volume=19000-10*pi*r*r
        axes=[("z",x,20,r,0,5),("x",20,28,r,0,5)]
        probes=[((30,20,20),False),((3,20,20),True),((30,20,3),True)]
    elif name=="key":
        b=(-12,-20,0,12,20,5)
        volume=4800-20*pi
        axes=[("z",-5,11,2,0,5)]
    elif name=="turn":
        b=(0,-10,-5,5,0,5)
        volume=500
    elif name in ("common","long","same"):
        x={"common":0,"long":145,"same":-5}[name]
        width=10 if name=="same" else 5
        b=(x,-5,0,x+width,5,10)
        volume=100*width
    elif name in ("ring","bigger"):
        outer=10 if name=="ring" else 12
        b=(-outer,-outer,0,outer,outer,6)
        volume=(450 if name=="ring" else 648)*pi
        axes=[("z",0,0,r,0,6) for r in [outer/2,outer]]
        for z in (.001,3,5.999):
            probes.extend([((outer*.75,0,z),True),((outer/2-.001,0,z),False)])
    else:
        assert name in ("plate","wide","diameter","suppressed","restored","swapped","renamed","undo","redo","row","nested")
        w=100 if name in ("plate","row","nested") else 120
        r=2.25 if w==100 or name=="wide" else 3
        b=(-w/2,-30,0,w/2,30,5)
        count=0 if name=="suppressed" else 2 if name=="row" else 4
        volume=5*(60*w-(4-pi)*16-count*pi*r*r)
        for i,j in product((-1,1),repeat=2):
            axes.append(("z",i*(w/2-4),26*j,4,0,5))
            if count==4 or (count==2 and j==-1):
                axes.append(("z",i*(w/2-8),22*j,r,0,5))
    for axis,x,y,r,lo,hi in axes:
        if r>=4 and name not in ("ring","bigger") or r>=10: continue
        for h in (lo+.001,(lo+hi)/2,hi-.001):
            probes.append(((x,y,h) if axis=="z" else (h,x,y),False))
    return b,volume,sorted(axes),probes

def axes_check(actual,expected):
    for a,e in zip(sorted(actual),sorted(expected),strict=True):
        assert a[0]==e[0]
        v.close(a[1:],e[1:],.0001)

def rims(points,axes):
    for axis,x,y,r,lo,hi in axes:
        points3=[p if axis=="z" else (p[1],p[2],p[0]) for p in points]
        for z in (lo,hi):
            angles=sorted(math.atan2(b-y,a-x) for a,b,c in points3
                          if abs(c-z)<.001 and abs(math.hypot(a-x,b-y)-r)<.01
                          and (r!=4 or ((a-x)*x>=-.001 and (b-y)*y>=-.001)))
            assert len(angles)>=12,(axis,x,y,r,z)
            gaps=[b-a for a,b in zip(angles,angles[1:]+[angles[0]+2*pi])]
            assert (max(gaps)<.16 if r!=4 else abs(max(gaps)-1.5*pi)<.02),(axis,x,y,r,z,max(gaps))

def case_sections(name,points,faces):
    """Check all four wall thicknesses and floor directly on the mesh."""
    w=80 if name=="case" else 90
    t=3 if name=="walls" else 2
    def section(axis,level):
        hits=[]
        for face in faces:
            for i,j in zip(face,(*face[1:],face[0])):
                a,b=points[i],points[j]
                if min(a[axis],b[axis])<level<max(a[axis],b[axis]):
                    u=(level-a[axis])/(b[axis]-a[axis])
                    hits.append(tuple(x+u*(y-x) for x,y in zip(a,b)))
        return hits
    # Non-vertex cuts avoid counting a shared vertex as a crossing.
    for z in (2.91,3.09,15.3,29.89):
        section_xy=section(2,z)
        distances=[min(w/2-abs(x),25-abs(y)) for x,y,_ in section_xy]
        assert distances and all(abs(d)<.05 or (z>3 and abs(d-t)<.05) for d in distances)
        if z>3:
            inner=[p for p,d in zip(section_xy,distances) if abs(d-t)<.05]
            v.close(v.bounds(inner),(-w/2+t,-25+t,z,w/2-t,25-t,z),.05)
    floor=[z for x,y,z in section(0,.37) if abs(y)<20]
    assert floor and abs(max(floor)-3)<.05 and abs(min(floor))<.05

class Directory:
    def __init__(self,path):self.path=path
    def read(self,name):return (self.path/name).read_bytes()

def check(folder,name):
    files=Directory(folder)
    b,volume,axes,probes=spec(name)
    s,=v.step(files,name+".step",1)
    assert len(list(v.shapes(s,TopAbs_SHELL)))==1
    result=v.measure(s)
    v.close(result["bounds_mm"],b,.0001)
    assert abs(result["volume_mm3"]-volume)<.001
    found=[(k,*a) for k,items in v.surfaces(s)[1].items() for a in items]
    axes_check(found,axes)
    classify=BRepClass3d_SolidClassifier(s)
    for p,material in probes:
        classify.Perform(v.gp_Pnt(*p),1e-7)
        assert classify.State()==(TopAbs_IN if material else TopAbs_OUT),(name,p)
    data=files.read(name+".3mf")
    meshes,items,_=v.package(data,wrapper)
    (part,pose),=items
    assert part=="root" and len(meshes)==1
    v.close(pose,(*v.IDENTITY[:9],max(0,-b[0]),max(0,-b[1]),-b[2]),.05)
    points,faces=meshes[part]
    v.close(v.bounds(points),b,.05)
    if name in ("case","wider","walls"):
        case_sections(name,points,faces)
    rims(points,axes)
    stl=files.read(name+".stl")
    for token in [b"solid-part",b"Overall width",b"history",b"parameters",b"configuration"]:
        assert token not in stl[:80] and token not in ZipFile(folder/(name+".3mf")).read("3D/3dmodel.model")
    m=v.mesh_volume(points,faces)
    t=v.stl(stl,[v.apply(pose,p) for p in points],faces)
    for x in [m,t]:
        assert abs(x/volume-1)<.002,(name,x,volume)
    result.update(cylinders=sorted(found),probes=len(probes),stl=t,core=m,triangles=len(faces),expected=volume)
    return result,points

def reject(fn,*args):
    try:fn(*args)
    except (AssertionError,ValueError):return
    raise AssertionError("accepted wrong geometry")

def verify(target):
    folder=root/target
    results={}
    for file in sorted(folder.glob("*.step")):
        name=file.stem
        results[name],points=check(folder,name)
        if name=="key":
            for x,y in [(5,11),(-5,10)]:
                wrong=[("z",x,y,2,0,5)]
                reject(axes_check,results[name]["cylinders"],wrong)
                reject(rims,points,wrong)
        if name=="wide":
            reject(axes_check,results[name]["cylinders"],spec("diameter")[2])
            reject(rims,points,spec("diameter")[2])
    assert len(results)==24
    meshes,items,_=v.package((folder/"planned.3mf").read_bytes(),wrapper)
    (part,pose),=items
    assert part=="part-001" and len(meshes)==1
    v.close(pose,(*v.IDENTITY[:9],128,128,0),.0001)
    pts,faces=meshes[part]
    v.close(v.bounds([v.apply(pose,p) for p in pts]),(78,98,0,178,158,5),.05)
    assert abs(v.mesh_volume(pts,faces)/spec("plate")[1]-1)<.002
    rims(pts,spec("plate")[2])
    return results

assert __debug__
report={t:verify(t) for t in ("native","worker")}
assert report["native"].keys()==report["worker"].keys()
report.update(negative_controls_per_target=6,planned_transform=[128,128,0],ocp=v.OCP.__version__,lib3mf=wrapper.GetLibraryVersion())
print(json.dumps(report,indent=2))
