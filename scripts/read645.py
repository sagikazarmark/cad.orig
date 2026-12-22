"""Rebuild browser prefixes, then measure exact and tessellated deliverables.
Usage: read645.py folder task [--offline]. No CAD source as dimension oracle.
"""
import json, math, sys, struct, tempfile, subprocess, shutil
from pathlib import Path
from math import pi, sqrt, tan, radians
from itertools import product
from OCP.GeomAbs import GeomAbs_Cone
from adapter import root,native,replay,run,load
import verify1 as v
import read62 as r

assert __debug__
task=sys.argv[2]
offline='--offline' in sys.argv
signs=list(product((-1,1),repeat=2))

def expected(name):
    probes=[]
    zaxes=[]
    cones=[]
    if name in ('reopened','redo'):name={'holes':'blindBottom','rail':'longer','carrier':'longer'}.get(task,'changed')
    if name=='undo':name={'holes':'blind','rail':'rail','carrier':'wider','ear':'drilled','hex':'drilled','case':'open','vesa':'both'}[task]
    if task=='holes':
        t=6 if name in ('stock','sink','overrun') else 8
        vol=1200*t
        if name!='stock':
            bottom=name in ('bottom','blindBottom')
            blind=name.startswith('blind')
            shaft=2.5 if name in ('shaft','angle','bottom') else 2
            mouth=4.5 if name in ('mouth','shaft','angle','bottom') else 4
            angle=30 if name in ('angle','bottom') else 45
            length=4 if blind else t
            depth=2 if blind else (mouth-shaft)/tan(radians(angle))
            z=lambda d:d if bottom else t-d
            zaxes.append((0,0,shaft,*sorted([z(depth),z(length)])))
            if blind:
                zaxes.append((0,0,mouth,*sorted([z(0),z(depth)])))
                vol-=pi*mouth**2*depth
            else:
                cones=[radians(angle)]
                vol-=pi*depth*(shaft**2+shaft*mouth+mouth**2)/3
            vol-=pi*shaft**2*(length-depth)
            for d in (.001,depth/2,depth+.05,length-.01):
                radius=shaft if d>=depth else mouth if blind else mouth-d*tan(radians(angle))
                for delta in (-.01,.01):probes.append(((radius+delta,0,z(d)),delta>0))
            if blind:probes.extend([((0,0,z(4.01)),True),((0,0,z(3.99)),False)])
    elif task=='case':
        wall=3 if name=='changed' else 2
        vol=120000
        if name not in ('stock','named'):
            vol-=(80-2*wall)*(50-2*wall)*27
            probes=[((0,0,2.99),True),((0,0,3.01),False),((37.5,0,25),wall==3)]
    elif task=='carrier':
        x=125 if name in ('wider','longer') else 123
        y=120 if name=='longer' else 119
        guides=0 if name in ('base','named','envelope','wall','right','left') else 1 if name=='one' else 2
        vol=4*x*y+guides*3*y*8
        if guides==2:
            for side in (-1,1):
                probes.extend([((side*(x/2-1),0,11),True),((side*(x/2-3.1),0,11),False)])
        if name in ('feet','opening','wider','longer'):
            zaxes=[(a*47.5,b*45.4,6.85,0,4) for a,b in signs]
            vol-=16*pi*6.85**2
            if name!='feet':
                vol-=1800
                probes.extend([((12,-20,2),False),((-12,20,2),True)])
    elif task=='vesa':
        vol=125000
        if name not in ('stock','named'):
            p=40 if name=='changed' else 37.5
            for x,y in signs:
                zaxes.append((x*p,y*p,2.5,0,8))
                vol-=50*pi
                if name!='inner':
                    zaxes.extend([(x*50,y*50,2,0,6),(x*50,y*50,4,6,8)])
                    vol-=56*pi
                    probes.extend([((x*50+3,y*50,6.01),False),((x*50+3,y*50,5.99),True)])
    elif task=='ear':
        vol=7200 if name in ('foot','wall','web') else 13440
        if name not in ('foot','wall','web','angle'):
            y=-2 if name=='changed' else -3
            zaxes=[(x*20,y+dy*3.5,2.5,0,4) for x,dy in signs]
            vol-=8*(35+pi*2.5**2)
            probes=[((0,-10,10),False),((0,12,10),True),((20,y+5.99,2),False),((20,y+6.01,2),True)]
            if name in ('drilled','changed'):
                vol-=25*pi
                probes.extend([((0,14,20),False),((0,14,22.51),True)])
    elif task=='hex':
        f=11.4 if name=='changed' else 10.4
        area=sqrt(3)*f*f/2
        vol=7200
        if name=='diamond':vol=4*f*f*2/sqrt(3)
        if name=='hex':vol=4*area
        if name in ('socket','drilled','changed'):
            vol-=3*area
            if name!='socket':
                vol-=5*pi*2.5**2
                zaxes=[(0,0,2.5,0,5)]
            for dx,dy in [(0,f/2),(f/sqrt(3),0)]:
                for factor in (.999,1.001):
                    probes.append(((dx*factor,dy*factor,7),factor>1))
            probes.extend([((3,0,4.99),True),((3,0,5.01),False)])
    elif task=='rail':
        length=130 if name=='longer' else 120
        vol=72*length
        if name!='stock':
            vol-=48*pi
            zaxes=[(a*(length/2-10),0,2,0,6) for a in (-1,1)]
        if name in ('rail','longer'):
            vol+=288
            probes=[((length/2-1,0,9),True),((-length/2+1,0,9),False)]
    else:raise ValueError(task)
    return vol,zaxes,probes,cones

def check(folder,name):
    vol,axes,probes,cones=expected(name)
    files=r.Directory(folder)
    obj,=v.step(files,name+'.step',1)
    assert len(list(v.shapes(obj,r.TopAbs_SHELL)))==1
    result=v.measure(obj)
    assert abs(result['volume_mm3']-vol)<.001,(task,name,result,vol)
    actual=v.surfaces(obj)[1]
    for a,b in zip(sorted(axes),sorted(actual['z']),strict=True):v.close(a,b,.0001)
    if task=='ear' and name in ('changed','drilled','reopened','undo','redo'):
        bore,=actual['y']
        v.close(bore,(0,20,2.5,11,15),.0001)
    angles=[]
    for face in v.shapes(obj,v.TopAbs_FACE):
        s=v.BRepAdaptor_Surface(v.TopoDS.Face(face))
        if s.GetType()==GeomAbs_Cone:angles.append(abs(s.Cone().SemiAngle()))
    v.close(angles,cones,1e-7)
    c=r.BRepClass3d_SolidClassifier(obj)
    for point,inside in probes:
        c.Perform(v.gp_Pnt(*point),1e-7)
        assert c.State()==(r.TopAbs_IN if inside else r.TopAbs_OUT),(name,point)
    meshes,items,_=v.package(files.read(name+'.3mf'),r.wrapper)
    (part,pose),=items
    assert part=='root' and len(meshes)==1
    pts,faces=meshes[part]
    v.close(v.bounds(pts),v.box(obj),.05)
    core=v.mesh_volume(pts,faces)
    placed=[v.apply(pose,p) for p in pts]
    v.close(v.bounds(placed)[:3],(0,0,0),.05)
    stl=v.stl(files.read(name+'.stl'),placed,faces)
    assert max(abs(value/vol-1) for value in (core,stl))<.002,(name,core,vol)
    result.update(expected=vol,axes=axes,probes=len(probes),angles=angles,mesh=round(core,6),stl=round(stl,6),pose=pose)
    return result

def assembly(nuc):
    label='nuc-fork' if nuc else 'assembly'
    design=root/('nuc-fork.json' if nuc else 'fork.json')
    if not offline:
        native.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory() as tmp:
            job=Path(tmp)/'job'
            run('generate',design,'--format','step,stl,3mf','--out',job)
            for ext in ('.step','.stl','.3mf'):
                shutil.copyfile(job/('assembly'+ext),native/(label+ext))
        for key,d in [('separated',design)]+([] if nuc else [('collision',root/'collision.json')]):
            data=subprocess.check_output(['target/release/cad','--json','interference',d])
            (root/(key+'.interference.json')).write_bytes(data)
    expected=[]
    if nuc:
        for x,y,w in [(0,0,150),(20,160,140)]:
            vol=6*(w*130-25*(4-pi)-pi*(13.7**2+25)-140)
            expected.append(((x-w/2,y-65,0,x+w/2,y+65,6),vol))
    else:
        for x,y,w in [(0,-70,110),(20,70,125)]:
            expected.append(((x-w/2,y-6,0,x+w/2,y+6,10),w*72+288-48*pi))
        expected.extend([((-62.5,-60,0,62.5,60,12),125*120*4+5760-16*pi*6.85**2-1800),
                         ((80,-15,0,140,15,30),13440-8*(35+pi*2.5**2)-25*pi)])
        pair,=load(root/'collision.interference.json')['pairs']
        assert pair['status']=='overlap' and pair['volume_mm3']>0
    pairs=load(root/'separated.interference.json')['pairs']
    assert len(pairs)==math.comb(len(expected),2) and all(p['status']=='separation' for p in pairs)
    for folder in [root,native]:
        files=r.Directory(folder)
        solids=v.step(files,label+'.step',len(expected))
        for bounds,vol in expected:
            obj,=[s for s in solids if abs(v.measure(s)['volume_mm3']-vol)<.001]
            v.close(v.box(obj),bounds,.0001)
            if nuc:
                axes=v.surfaces(obj)[1]['z']
                x=(bounds[0]+bounds[3])/2
                y=(bounds[1]+bounds[4])/2
                for a,b in signs:
                    foot=(x+a*47.5,y+.475+b*90.85/2,6.85,0,6)
                    assert any(math.dist(axis,foot)<.0001 for axis in axes)
                    for dy in (-3.5,3.5):
                        assert any(math.dist(axis,(x+a*(bounds[3]-x-8),y+30*b+dy,2.5,0,6))<.0001 for axis in axes)
            elif bounds[4]-bounds[1]==12:
                x=(bounds[0]+bounds[3])/2
                y=(bounds[1]+bounds[4])/2
                cylinders=sorted(v.surfaces(obj)[1]['z'])
                for axis,center in zip(cylinders,[bounds[0]+10,bounds[3]-10],strict=True):
                    v.close(axis,(center,y,2,0,6),.0001)
                classifier=r.BRepClass3d_SolidClassifier(obj)
                for sign,inside in [(-1,False),(1,True)]:
                    classifier.Perform(v.gp_Pnt(x+sign*(bounds[3]-x-1),y,9),1e-7)
                    assert classifier.State()==(r.TopAbs_IN if inside else r.TopAbs_OUT)
        meshes,items,_=v.package(files.read(label+'.3mf'),r.wrapper)
        assert len(items)==len(meshes)==len(expected)
        stl=files.read(label+'.stl')
        cursor=84
        left=0
        for (key,pose),(bounds,target) in zip(items,expected,strict=True):
            pts,faces=meshes[key]
            vol=v.mesh_volume(pts,faces)
            assert abs(vol/target-1)<.002
            width,depth,height=[bounds[i+3]-bounds[i] for i in range(3)]
            v.close(pose,(*v.IDENTITY[:9],left+width/2,depth/2,0),.05)
            placed=[v.apply(pose,p) for p in pts]
            v.close(v.bounds(placed),(left,0,0,left+width,depth,height),.05)
            left+=width+5
            end=cursor+50*len(faces)
            v.stl(stl[:80]+struct.pack('<I',len(faces))+stl[cursor:end],placed,faces)
            cursor=end
        assert cursor==len(stl)
    return expected

def prefixes():
    # adapter.py checks the round cut onwards. Include unchanged stock
    # during naming and the feet-only state in this milestone's readback.
    for folder in (root,native):
        files=r.Directory(folder)
        for row in load(root/'adapter.log.json'):
            name=row['name']
            if name=='round':break
            solid,=v.step(files,name+'.step',1)
            assert len(list(v.shapes(solid,r.TopAbs_SHELL)))==1
            volume=5*(140*130-25*(4-pi)-(pi*13.7**2 if name=='feet' else 0))
            assert abs(v.measure(solid)['volume_mm3']-volume)<.001
            axes=[(a*65,b*60,5,0,5) for a,b in signs]
            if name=='feet':axes.extend((a*47.5,b*45.4,6.85,0,5) for a,b in signs)
            for a,b in zip(sorted(axes),sorted(v.surfaces(solid)[1]['z']),strict=True):v.close(a,b,.0001)
            meshes,items,_=v.package(files.read(name+'.3mf'),r.wrapper)
            (key,pose),=items
            v.close(pose,(*v.IDENTITY[:9],70,65,0),.05)
            pts,faces=meshes[key]
            placed=[v.apply(pose,p) for p in pts]
            assert abs(v.mesh_volume(pts,faces)/volume-1)<.002
            assert abs(v.stl(files.read(name+'.stl'),placed,faces)/volume-1)<.002

if task=='nuc':
    print(json.dumps(assembly(True)))
elif task=='prefixes':
    prefixes()
else:
    if not offline:replay('rack')
    report={}
    for name in [row['name'] for row in load(root/'rack.log.json')]:
        report[name]=check(root,name)
        assert check(native,name)==report[name]
    if task=='rail':report['assembly']=assembly(False)
    print(json.dumps(report,indent=2))
