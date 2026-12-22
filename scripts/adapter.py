"""Rebuild accepted browser prefixes separately and inspect actual files.
Run with --offline to omit the CLI and use already extracted native files.
"""
import json, math, subprocess, sys, tempfile, shutil, os
from pathlib import Path
from itertools import product
import read62 as read
import verify1 as v
from zipfile import ZipFile

assert __debug__
root = Path(sys.argv[1])
native = root/'native'
def load(f): return json.loads(f.read_text())
def run(*args):
    subprocess.run([Path(os.getenv('CARGO_TARGET_DIR','target'))/'release/cad',*args],
                   check=True,stdout=subprocess.DEVNULL,timeout=40)

def replay(mode='adapter'):
    native.mkdir(exist_ok=True)
    for row in load(root/(mode+'.log.json')):
        source=root/(row['name']+'.json')
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp)
            if row['command'] is None:
                initial=source
                edits=[]
            else:
                edits.append(row['command'])
                (p/'batch').write_text(json.dumps(edits))
                run('solid','replay',p/'batch','--source',initial,'--out',p/'applied')
                assert load(p/'applied/design.json')==load(source)
            run('generate',source,'--out',p/'job','--format','step,stl,3mf')
            for ext in ['.step','.stl','.3mf']:
                shutil.copyfile(p/'job/parts'/('root'+ext),native/(row['name']+ext))
    project=root/'arranged.cadproject.json'
    if project.exists():
        with tempfile.TemporaryDirectory() as tmp:
            dest=Path(tmp)/'plate'
            run('prepare','export',project,'--plate','1','--accept-recentering','--out',dest)
            shutil.copyfile(next(dest.glob('*.3mf')),native/'arranged.3mf')

def check(folder,name,w,t,pitch,dy,slots=False):
    area=130*w-25*(4-math.pi)-math.pi*(13.7**2+25)-(140 if slots else 0)
    axes=[]
    probes=[]
    for a,b in product([-1,1],repeat=2):
        x,y=a*47.5,b*pitch/2+dy
        i,j=a*(w/2-8),b*30
        axes.extend([('z',a*(w/2-5),b*60,5,0,t),('z',x,y,6.85,0,t)])
        for z in [0.001,t/2,t-.001]:
            for delta in [-.01,.01]:
                probes.extend([((x,y+6.85+delta,z),delta>0),
                    ((i+2.5+delta,j,z),delta>0),
                    ((i,j+(6 if slots else 2.5)+delta,z),delta>0)])
            probes.extend([((x,y,z),False),((i,j,z),False),((i+4,j,z),True)])
        for off in ([-3.5,3.5] if slots else [0]):
            axes.append(('z',i,j+off,2.5,0,t))
    files=read.Directory(folder)
    solid,=v.step(files,name+'.step',1)
    assert len(list(v.shapes(solid,read.TopAbs_SHELL)))==1
    result=v.measure(solid)
    bounds=(-w/2,-65,0,w/2,65,t)
    v.close(result['bounds_mm'],bounds,.0001)
    assert abs(result['volume_mm3']-area*t)<.001
    actual=sorted(('z',*c) for c in v.surfaces(solid)[1]['z'])
    for left,right in zip(actual,sorted(axes),strict=True):v.close(left[1:],right[1:],.0001)
    classifier=read.BRepClass3d_SolidClassifier(solid)
    for point,inside in probes:
        classifier.Perform(v.gp_Pnt(*point),1e-7)
        assert classifier.State()==(read.TopAbs_IN if inside else read.TopAbs_OUT),point
    # Check curved mesh ends independently of the STEP reader.
    meshes,items,_=v.package(files.read(name+'.3mf'),read.wrapper)
    (part,pose),=items
    assert part=='root' and len(meshes)==1
    v.close(pose,(*v.IDENTITY[:9],w/2,65,0),.05)
    points,faces=meshes['root']
    v.close(v.bounds(points),bounds,.05)
    core=v.mesh_volume(points,faces)
    with ZipFile(folder/(name+'.3mf')) as z:
        for token in [b'solid-part',b'history',b'parameters',b'configuration',b'private.cadproject']:
            for data in [files.read(name+'.step'),files.read(name+'.stl')[:80],z.read('3D/3dmodel.model')]:
                assert token not in data
    if name=='reopened' and (folder/'arranged.3mf').exists():
        packed,build,_=v.package(files.read('arranged.3mf'),read.wrapper)
        (key,transform),=build
        assert key=='part-001' and len(packed)==1
        v.close(transform,(*v.IDENTITY[:9],128,128,0),.0001)
        pts,tris=packed[key]
        v.close(v.bounds(pts),bounds,.05)
        assert abs(v.mesh_volume(pts,tris)-core)<.001
        result['prepared']=transform
    stl=v.stl(files.read(name+'.stl'),[v.apply(pose,p) for p in points],faces)
    for value in (core,stl):assert abs(value/(area*t)-1)<.002
    result.update(core=core,stl=stl,pose=pose,axes=actual,probes=len(probes),expected=area*t)
    for _,x,y,r,lo,hi in axes:
        for z in [lo,hi]:
            angles=sorted(math.atan2(b-y,a-x) for a,b,c in points
                if abs(c-z)<.001 and abs(math.hypot(a-x,b-y)-r)<.01)
            assert len(angles)>=12
            gap=max(b-a for a,b in zip(angles,angles[1:]+[angles[0]+2*math.pi]))
            if r==5: assert abs(gap-1.5*math.pi)<.02
            elif r==2.5 and slots: assert abs(gap-math.pi)<.02
            else: assert gap<.16
    return result

if __name__=='__main__':
    if '--offline' not in sys.argv: replay()
    # The plate reader's rim check assumes full bores or R4 corners.
    # Use the general angular coverage test above for this study.
    report={}
    for label,folder in [('browser',root),('native',native)]:
        cases=[('round',140,5,90.8,0),('pitch',140,5,90.85,0),
               ('signed',140,5,90.85,.475),('wide',150,5,90.85,.475),
               ('thick',150,6,90.85,.475)]
        if (folder/'slots.step').exists():
            cases.extend([('slots',150,6,90.85,.475,True),('roundAgain',150,6,90.85,.475),('slotsAgain',150,6,90.85,.475,True)])
        cases.append(('reopened',150,6,90.85,.475,(folder/'slots.step').exists()))
        report[label]={args[0]:check(folder,*args) for args in cases}
        for offset in [-.475,0]:
            try: check(folder,'signed',140,5,90.85,offset)
            except AssertionError: pass
            else: raise AssertionError('reflected or stale rows accepted')
    print(json.dumps(report,indent=2))
