"""Independent analytic controls for revolved sections and mirrored slots."""
from math import pi, atan
import json,sys
from OCP.GeomAbs import GeomAbs_Cone
from adapter import root,native,replay
import verify1 as v
import read62 as r

assert __debug__
if '--offline' not in sys.argv:replay('profiles')
def check(folder,name):
    files=r.Directory(folder)
    solid,=v.step(files,name+'.step',1)
    assert len(list(v.shapes(solid,r.TopAbs_SHELL)))==1
    result=v.measure(solid)
    cones=[]
    for face in v.shapes(solid,v.TopAbs_FACE):
        surface=v.BRepAdaptor_Surface(v.TopoDS.Face(face))
        if surface.GetType()==GeomAbs_Cone:cones.append(abs(surface.Cone().SemiAngle()))
    probes=[]
    if name.startswith(('Stepped','Tapered')):
        cut=name.endswith('Cut')
        taper=name.startswith('Tapered')
        bounds=(-20,-15,0,20,15,6) if cut else (-4,-4,0,4,4,8)
        z=4 if cut else 5
        h=6 if cut else 8
        radius=2+(h-z)*2/3 if taper else 4
        volume=pi*(4*z+(h-z)*(4+2*radius+radius**2)/3)
        if not taper:volume=pi*(4*z+(h-z)*16)
        if cut:volume=7200-volume
        axes=[(0,0,2,0,z)]
        if taper:v.close(cones,[atan(2/3)],1e-7)
        else:
            assert not cones
            axes.append((0,0,4,z,h))
        for height in (.001,z-.001,z+.1,h-.001):
            rad=2 if height<z else (2+(height-z)*2/3 if taper else 4)
            for dx in [-.005,.005]:
                probes.append(((rad+dx,0,height),(dx>0)==cut))
    else:
        bounds=(-24,-16,0,24,16,6)
        volume=48*32*6-12*(35+pi*2.5**2)
        axes=[]
        for x in ([9,-7] if name=='pair' else [11,-9]):
            for y in [-8.5,-1.5]:axes.append((x,y,2.5,0,6))
            for z in [.001,3,5.999]:
                for delta in [-.01,.01]:
                    probes.extend([((x+2.5+delta,-5,z),delta>0),((x,1+delta,z),delta>0)])
    v.close(result['bounds_mm'],bounds,.0001)
    assert abs(result['volume_mm3']-volume)<.001,(name,result,volume)
    actual=sorted(v.surfaces(solid)[1]['z'])
    for a,b in zip(actual,sorted(axes),strict=True):v.close(a,b,.0001)
    classifier=r.BRepClass3d_SolidClassifier(solid)
    for point,inside in probes:
        classifier.Perform(v.gp_Pnt(*point),1e-7)
        assert classifier.State()==(r.TopAbs_IN if inside else r.TopAbs_OUT),(point,inside)
    meshes,items,_=v.package(files.read(name+'.3mf'),r.wrapper)
    (part,pose),=items
    assert part=='root' and len(meshes)==1
    v.close(pose,(*v.IDENTITY[:9],-bounds[0],-bounds[1],0),.05)
    points,faces=meshes[part]
    v.close(v.bounds(points),bounds,.05)
    core=v.mesh_volume(points,faces)
    stl=v.stl(files.read(name+'.stl'),[v.apply(pose,p) for p in points],faces)
    for value in (core,stl):assert abs(value/volume-1)<.002
    return dict(result,axes=actual,cones=cones,probes=len(probes),expected=volume,core=core,stl=stl)
print(json.dumps({label:{n:check(f,n) for n in ('Stepped','SteppedCut','Tapered','TaperedCut','pair','linked','linkedOpen')}
                  for label,f in [('browser',root),('native',native)]},indent=2))
