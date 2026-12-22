"""Read actual downloads. Expected geometry comes from plan.md, never the Design."""
from pathlib import Path
import sys, json, math
from itertools import product
from zipfile import ZipFile
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.TopAbs import TopAbs_IN, TopAbs_OUT, TopAbs_SHELL
import lib3mf
import verify1 as v

assert __debug__
wrapper = lib3mf.get_wrapper()

class Directory:
    def __init__(self, path): self.path = path
    def read(self, name): return (self.path/name).read_bytes()

def check(folder, name, bounds, volume, axes=(), probes=()):
    files = Directory(folder)
    solid, = v.step(files, name+'.step', 1)
    assert len(list(v.shapes(solid, TopAbs_SHELL))) == 1
    result = v.measure(solid)
    v.close(result['bounds_mm'], bounds, .0001)
    assert abs(result['volume_mm3']-volume)<.001, (name,result,volume)
    actual = sorted((k,*a) for k,items in v.surfaces(solid)[1].items() for a in items)
    for a,b in zip(actual,sorted(axes),strict=True):
        assert a[0]==b[0]
        v.close(a[1:],b[1:],.0001)
    classify = BRepClass3d_SolidClassifier(solid)
    for point,inside in probes:
        classify.Perform(v.gp_Pnt(*point),1e-7)
        assert classify.State()==(TopAbs_IN if inside else TopAbs_OUT),(name,point)
    meshes,items,_=v.package(files.read(name+'.3mf'),wrapper)
    (part,pose),=items
    assert part=='root' and len(meshes)==1
    v.close(pose,(*v.IDENTITY[:9],max(0,-bounds[0]),max(0,-bounds[1]),-bounds[2]),.05)
    points,faces=meshes[part]
    v.close(v.bounds(points),bounds,.05)
    rims(points,axes)
    if name in ('case','wider','walls','caseOpen'):
        walls(points,faces,bounds[3],2 if name in ('case','wider') else 3)
    if name in ('window','shifted','windowOpen'):
        x=9 if name=='window' else -7
        inside=[p for p in points if abs(p[0])<23 and abs(p[1])<15]
        v.close(v.bounds(inside),(x-6,-9,0,x+6,-1,6),.05)
        for corner in product((x-6,x+6),(-9,-1),(0,6)):
            assert min(math.dist(corner,p) for p in inside)<.05
    core=v.mesh_volume(points,faces)
    stl=v.stl(files.read(name+'.stl'),[v.apply(pose,p) for p in points],faces)
    for value in (core,stl): assert abs(value/volume-1)<.002
    for token in [b'solid-part',b'history',b'parameters',b'configuration',b'private.cadproject']:
        for data in (files.read(name+'.step'),files.read(name+'.stl')[:80],
                     ZipFile(folder/(name+'.3mf')).read('3D/3dmodel.model')):
            assert token not in data
    result.update(core=core,stl=stl,pose=pose,axes=actual,probes=len(probes),expected=volume)
    return result

def rims(points,axes):
    for axis,x,y,r,lo,hi in axes:
        xyz=[p if axis=='z' else (p[1],p[2],p[0]) for p in points]
        for z in (lo,hi):
            angles=sorted(math.atan2(b-y,a-x) for a,b,c in xyz
                          if abs(c-z)<.001 and abs(math.hypot(a-x,b-y)-r)<.01
                          and (r!=4 or ((a-x)*x>=-.001 and (b-y)*y>=-.001)))
            assert len(angles)>=12,(axis,x,y,r,z)
            gap=max(b-a for a,b in zip(angles,angles[1:]+[angles[0]+2*math.pi]))
            assert gap<.16 if r!=4 else abs(gap-1.5*math.pi)<.02

def walls(points,faces,half,t):
    def section(axis,level):
        for face in faces:
            for i,j in zip(face,(*face[1:],face[0])):
                a,b=points[i],points[j]
                if min(a[axis],b[axis])<level<max(a[axis],b[axis]):
                    u=(level-a[axis])/(b[axis]-a[axis])
                    yield tuple(x+u*(y-x) for x,y in zip(a,b))
    for z in (2.91,3.09,15.3,29.89):
        inner=[p for p in section(2,z) if min(half-abs(p[0]),25-abs(p[1]))>.05]
        if z>3:v.close(v.bounds(inner),(-half+t,-25+t,z,half-t,25-t,z),.05)
        else:assert not inner
    floor=[z for x,y,z in section(0,.37) if abs(y)<20]
    v.close((min(floor),max(floor)),(0,3),.05)

def expected(name):
    axes,probes=[],[]
    if name in ('box','plain','window','shifted','windowOpen'):
        b=(-24,-16,0,24,16,6)
        volume=9216
        if name not in ('box','plain'):
            volume-=576
            x=9 if name=='window' else -7
            for z in (.001,3,5.999):
                probes.extend([((x,-5,z),False),((2-x,-5,z),True)])
                for sign,delta in product((-1,1),(-.001,.001)):
                    probes.extend([((x+sign*(6+delta),-5,z),delta>0),((x,-5+sign*(4+delta),z),delta>0)])
    elif name in ('outer','wall','case','wider','walls','caseOpen'):
        w=80 if name in ('outer','wall','case') else 90
        t=3 if name in ('walls','caseOpen') else 2
        b=(-w/2,-25,0,w/2,25,30)
        volume=1500*w
        if name not in ('outer','wall'):
            volume-=27*(w-2*t)*(50-2*t)
            probes=[((0,0,z),z<3) for z in (.001,2.999,3.001,29.999)]
            for z,sign,delta in product((3.1,15,29.999),(-1,1),(-.001,.001)):
                probes.extend([(((w/2-t+delta)*sign,0,z),delta>0),((0,(25-t+delta)*sign,z),delta>0)])
    elif name in ('base','foot','upright','web'):
        b=(-30,-20,0,30,20,5) if name=='base' else (0,0,0,60,40,5)
        volume=12000
    elif name in ('joined','drill','vertical','turned','horizontal','bracket','larger','moved','bracketOpen'):
        b=(0,0,0,60,40,40)
        volume=19000
        probes=[((30,20,20),False),((3,20,20),True),((30,20,3),True)]
        if name in ('bracket','larger','moved','bracketOpen'):
            r=2.5 if name=='bracket' else 3
            x=42 if name in ('moved','bracketOpen') else 45
            volume-=10*math.pi*r*r
            axes=[('z',x,20,r,0,5),('x',20,28,r,0,5)]
    elif name.startswith('common'):
        b=(0,-5,0,5,5,10)
        volume=500
    else:
        w=100 if name in ('stock','named','inset','plate','review','fixture') else 120
        r=2.25 if w==100 or name in ('wide','after','revert') or name.startswith('key') else 3
        holes=name not in ('stock','named','inset','suppressed','keySuppressed')
        b=(-w/2,-30,0,w/2,30,5)
        volume=5*(60*w-16*(4-math.pi)-(4*math.pi*r*r if holes else 0))
        for i,j in product((-1,1),repeat=2):
            axes.append(('z',i*(w/2-4),26*j,4,0,5))
            if holes:axes.append(('z',i*(w/2-8),22*j,r,0,5))
    for axis,x,y,r,lo,hi in axes:
        if r==4:continue
        for h in (lo+.001,(lo+hi)/2,hi-.001):
            probes.append(((x,y,h) if axis=='z' else (h,x,y),False))
    return b,volume,axes,probes

def planned(folder,name):
    with ZipFile(folder/(name+'.3mf')) as z:
        for item in z.namelist():
            data=z.read(item)
            assert not any(token in data for token in (b'New project',b'Nominal',b'history',b'parameters',b'solid-part',b'Thickness'))
    meshes,items,_=v.package((folder/(name+'.3mf')).read_bytes(),wrapper)
    (part,pose),=items
    assert part=='part-001' and len(meshes)==1
    v.close(pose,(*v.IDENTITY[:9],128,128,0),.0001)
    pts,faces=meshes[part]
    v.close(v.bounds([v.apply(pose,p) for p in pts]),(68,98,0,188,158,5),.05)
    assert abs(v.mesh_volume(pts,faces)/expected('after')[1]-1)<.002
    rims(pts,expected('after')[2])
    return pose

def verify(root):
    report={}
    for path in sorted(root.glob('*/parity.json')):
        folder=path.parent
        for target in (folder,folder/'native'):
            results={}
            for row in json.loads(path.read_text()):
                name=row['name']
                if row['error']:
                    assert row['error']=='build.empty'
                    assert not any((target/(name+'.'+ext)).exists() for ext in ('step','stl','3mf'))
                    continue
                results[name]=check(target,name,*expected(name))
            for actual,wrong in [('moved','larger'),('shifted','window'),('diameter','wide')]:
                if actual in results:
                    try:check(target,actual,*expected(wrong))
                    except (AssertionError,ValueError):pass
                    else:raise AssertionError((actual,wrong))
            if 'shifted' in results:
                b,volume,axes,probes=expected('shifted')
                try:check(target,'shifted',b,volume,axes,[((-x,y,z),inside) for (x,y,z),inside in probes])
                except AssertionError:pass
                else:raise AssertionError("equal-volume reflection accepted")
            report[str(target.relative_to(root))]=results
            print(target,len(results),'verified')
    if (root/'plate').is_dir():
        report['planned']=[planned(target,n) for target in (root/'plate',root/'plate/native') for n in ('planned','reviewed')]
    assert report
    return json.dumps(report,indent=2,sort_keys=True)

if __name__=='__main__':
    root=Path(sys.argv[1])
    if (root/'box.step').exists():print(json.dumps(check(root,'box',*expected('box'))))
    elif '--compare' in sys.argv:assert (root/'geometry.json').read_text()==verify(root)
    else:(root/'geometry.json').write_text(verify(root))
