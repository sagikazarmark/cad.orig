"""Private M6.2 recorded evidence; standard library only."""
from pathlib import Path
from math import ceil
from statistics import median
import sys, json

assert __debug__
root=Path(sys.argv[1])
def load(name):return json.loads((root/(name+'.json')).read_text())
def stats(data):
    p=sorted(data)
    return '%.2f / %.2f'%(median(p),p[ceil(.95*len(p))-1])

g=load('geometry')
for mode in ('plate','other','wide','narrow'):
    states=load(mode+'/parity')
    log=load(mode+'/'+mode+'.log')
    assert len(states)==len(log)==dict(plate=18,other=23,wide=14,narrow=14)[mode]
    revision=0
    for row,step in zip(states,log):
        name=row['name']
        assert step['name']==name
        if step['command'] is None:revision=0
        else:
            assert step['command']['expected_revision']==revision
            revision+=1
        assert row['revision']==revision
        if row['error']:
            assert step['error']==row['error']=='build.empty'
            continue
        for key in [mode,mode+'/native']:
            r=g[key][name]
            assert abs(row['volume']-r['expected'])<.001
            assert abs(r['volume_mm3']-r['expected'])<.001
            for kind in ('core','stl'):assert abs(r[kind]/r['expected']-1)<.002
        assert g[mode][name]['axes']==g[mode+'/native'][name]['axes']
    print(mode,len(states),'states;',len(g[mode]),'successful')
assert len(g['planned'])==2
assert load('faults/faults')['draftDownloads']==0
bench=load('bench')
rows=bench['rows']
assert len(rows)>=20
print('cold',bench['cold'],'warm observations',len(rows),'input ms',stats([r['input'] for r in rows]))
for action in ('change','undo'):
    print(action,{k:stats([r[action][k] for r in rows]) for k in ('time','save','worker','solid')},
          sum(r[action]['jobs'] for r in rows),'builds')
print('rapid',bench['rapid'],'large',bench['large'])
points=load('soak')['checkpoints']
assert points[0]['cycle']==0 and points[-1]['cycle']>=1000
assert all(p['active'] is None and int(p['undo'])==int(p['redo'])==0 for p in points)
for key in ('jobs','bytes','allocations','resident','entries','capacity','heap'):
    print(key,'→'.join(str(p[key]) for p in points))
