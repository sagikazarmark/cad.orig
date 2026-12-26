"""Use the browser snapshot as input. CLI controls and independent readers."""
import json, sys, tempfile, subprocess, math, os
from pathlib import Path
import read62 as r
import verify1 as v
assert __debug__
folder = Path(sys.argv[1])
def load(name):return json.loads((folder/(name+'.json')).read_text())
def cmd(*args,code=0,bin=os.environ.get('CAD','target/release/cad')):
    p=subprocess.run([bin,*args],capture_output=True,timeout=45)
    assert p.returncode==code,(args,p.stderr[:600])
    return p.stdout

def live(tmp):
    def snap(name,*args,ok=True):
        out=tmp/name
        cmd('snapshot',*args,'--out',out,code=0 if ok else 1)
        if not ok:assert not out.exists()
        return out/'design.json'
    part=folder/'reopened.json'
    assembly=snap('one','new',part)
    assert json.loads(assembly.read_text())==load('assembly')
    if len(sys.argv)>2:cmd('validate',assembly,code=1,bin=sys.argv[2])
    extracted=snap('extract','extract',assembly,'body')
    assert json.loads(extracted.read_text())==load('reopened')
    shared=folder/'shared.json'
    second=load('shared')['parameters']['instances'][1]['id']
    fork=snap('fork','fork',shared,second,'other')
    snap('recursive','replace',fork,'body',fork,ok=False)
    rotated=json.loads(fork.read_text())
    parent=rotated['parameters']['instances'][0]
    parent.update(rotation=[0,0,90],translation=[10,20,30])
    path=tmp/'rotated.json'
    path.write_text(json.dumps(rotated))
    frames=lambda f:json.loads(cmd('snapshot','frames',f))
    member='f12' if (folder/'slots.json').exists() else 'f8'
    name=next(f['key'] for f in frames(path)[0]['frames'] if f'.tool/{member}/1/1:' in f['key'])
    assert name.startswith('part:v2:')
    pair=snap('pair','attach',path,second,'first',name,'part:v2:datum.xy')
    raised=json.loads(pair.read_text())
    raised['parameters']['instances'][1]['translation'][2]=10
    assembly2=folder/'raised.json'
    assembly2.write_text(json.dumps(raised,indent=2))
    for label,model in [('raised',assembly2),('overlap',folder/'attached.json')]:
        (folder/(label+'.interference.json')).write_bytes(cmd('--json','interference',model))
    cmd('generate',assembly2,'--format','step,3mf','--out',tmp/'raised')
    for ext in ['step','3mf']:
        (folder/('raised.'+ext)).write_bytes((tmp/'raised'/('assembly.'+ext)).read_bytes())
    changed=snap('resize','replace',pair,'body',folder/'detached.json')
    snap('cycle','attach',pair,'first',second,name,'part:v2:datum.xy',ok=False)
    snap('missing','replace',pair,'body',folder/'stock.json',ok=False)
    detached=snap('detached','detach',changed,second)
    snap('repair','replace',detached,'body',folder/'stock.json')
    for label,source,y in [('pair',pair,87),('changed',changed,82),('free',detached,82)]:
        rows=frames(source)
        v.close(rows[1]['pose']['origin_mm'],(-20,y,29),1e-8)
        v.close(rows[1]['pose']['x'],(0,1,0),1e-8)
        (folder/(label+'.frames.json')).write_text(json.dumps(rows,indent=2))
    cmd('generate',assembly,'--format','step,stl,3mf','--out',tmp/'job')
    for ext in ['step','stl','3mf']:
        (folder/('cli.'+ext)).write_bytes((tmp/'job/parts'/('body.'+ext)).read_bytes())

if '--offline' not in sys.argv:
    with tempfile.TemporaryDirectory() as tmp:live(Path(tmp))
assert load('assembly')['parameters']['definitions'][0]['component']==load('reopened')
assert load('updated')['parameters']['definitions'][0]['component']==load('detached')
for k,y in [('pair',87),('changed',82),('free',82)]:
    v.close(load(k+'.frames')[1]['pose']['origin_mm'],(-20,y,29),1e-8)
for name in ['assembly','cli']:
    expected=6*(150*130-25*(4-math.pi)-math.pi*(13.7**2+25))
    if (folder/'slots.json').exists():expected-=840
    files=r.Directory(folder)
    solid,=v.step(files,name+'.step',1)
    assert abs(v.measure(solid)['volume_mm3']-expected)<.001
    v.close(v.box(solid),(-75,-65,0,75,65,6),.0001)
    meshes,items,_=v.package(files.read(name+'.3mf'),r.wrapper)
    (key,pose),=items
    points,faces=meshes[key]
    assert abs(v.mesh_volume(points,faces)/expected-1)<.002
    v.close(pose,(*v.IDENTITY[:9],75,65,0),.05)
    v.stl(files.read(name+'.stl'),[v.apply(pose,p) for p in points],faces)
    print(name,key,expected,'verified')
for label,status in [('raised','separation'),('overlap','overlap')]:
    finding,=load(label+'.interference')['pairs']
    assert finding['status']==status
    if status=='overlap':assert finding['volume_mm3']>0
solids=sorted(v.step(files,'raised.step',2),key=lambda obj:v.box(obj)[2])
for solid,(x,y,z) in zip(solids,[(10,20,30),(-20,87,39)],strict=True):
    v.close(v.box(solid),(x-65,y-75,z,x+65,y+75,z+6),.0001)
    assert abs(v.measure(solid)['volume_mm3']-expected)<.001
    feet=sorted(c for c in v.surfaces(solid)[1]['z'] if abs(c[2]-6.85)<1e-5)
    for c,point in zip(feet,sorted((x-dy,y+dx) for dx in [-47.5,47.5] for dy in [-44.95,45.9]),strict=True):
        v.close(c[:2],point,.0001)
meshes,items,_=v.package(files.read('raised.3mf'),r.wrapper)
assert len(items)==2 and len(meshes)==2
for part,pose in items:
    points,faces=meshes[part]
    assert abs(v.mesh_volume(points,faces)/expected-1)<.002
    assert abs(v.bounds([v.apply(pose,p) for p in points])[2])<.05
print('world STEP, interference and separate print placement verified')
