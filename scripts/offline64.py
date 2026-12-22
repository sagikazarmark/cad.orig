"""Verify the extracted private archive; optional OCP/lib3mf geometry replay."""
from hashlib import sha256
from pathlib import Path
import json, math, sys, subprocess

assert __debug__
root=Path(sys.argv[1]).resolve()
for line in (root/'SHA256SUMS').read_text().splitlines():
    digest,name=line.split('  ',1)
    path=root/name
    assert path.resolve().is_relative_to(root) and not path.is_symlink()
    assert sha256(path.read_bytes()).hexdigest()==digest,name

def load(path):return json.loads(path.read_text())
def run(script,*args):
    return subprocess.check_output([sys.executable,'-B',root/'scripts'/script,*args],cwd=root)
data=root/'evidence'
run('summary61.py',data/'legacy')
print('Legacy corpus and warm job receipts verified')
for phase in ('before','m625','m63','m64'):
    path=data/phase/'adapter'
    log=load(path/'adapter.log.json')
    assert log[0]['command'] is None and log[-1]['command'] is None
    for i,row in enumerate(log[1:-1]):assert row['command']['expected_revision']==i
    volume=6*(150*130-25*(4-math.pi)-math.pi*(13.7**2+25)-(140 if phase=='m64' else 0))
    assert abs(log[-1]['volume']-volume)<.001
    assert load(path/'reopened.json')==load(path/('slots.json' if phase=='m64' else 'thick.json'))
    report=load(path/'geometry.json')
    for side in ['native','browser']:
        for case in report[side].values():
            assert abs(case['expected']-case['volume_mm3'])<.001
        if phase!='before':assert 'prepared' in report[side]['reopened']
    if phase in ('m63','m64'):
        assert load(path/'assembly.json')['parameters']['definitions'][0]['component']==load(path/'reopened.json')
        rows=load(data/phase/'poses.json')
        assert len(rows)>=20
        for key in ('Duplicate','Undo'):
            series=sorted(r[key]['time'] for r in rows)
            assert all(r[key]['cache']['solid_builds']==0 for r in rows)
            print(phase,key,'p95',series[math.ceil(.95*len(rows))-1])
        if '--geometry' in sys.argv:print(run('snapshot63.py',path,'--offline').decode())
    if '--geometry' in sys.argv:assert json.loads(run('adapter.py',path,'--offline'))==report
    print(phase,len(log),'steps',volume,'mm3')
for phase,mode in [('m625','history'),('m625','soak'),('m64','history')]:
    samples=load(data/phase/(mode+'.json'))['checkpoints']
    assert samples[-1]['cycle']>=1000
    for field in ('bytes','allocations','resident','entries'):
        assert samples[-1][field]<=samples[0][field]*1.01
    print(phase,mode,samples[-1]['cycle'],'cycles',samples[-1]['bytes'],'bytes')
if '--geometry' in sys.argv:
    path=data/'m64/profiles'
    assert json.loads(run('profiles64.py',path,'--offline'))==load(path/'geometry.json')
    run('read62.py',data/'editor','--compare')
print(run('studio_summary.py',data).decode())
print('Verified',root.name)
