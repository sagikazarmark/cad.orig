"""Private M6.2 recorded evidence; standard library only."""
from pathlib import Path
from math import ceil
from statistics import median
import sys, json

assert __debug__
root=Path(sys.argv[1])
def load(name):return json.loads((root/(name+'.json')).read_text())
def p95(data):return sorted(data)[ceil(.95*len(data))-1]
def stats(data):
    p=sorted(data)
    return '%.2f / %.2f'%(median(p),p[ceil(.95*len(p))-1])

g=load('geometry')
for mode in ('plate','other','wide','narrow'):
    states=load(mode+'/parity')
    log=load(mode+'/'+mode+'.log')
    assert len(states)==len(log)==dict(plate=18,other=23,wide=14,narrow=14)[mode]
    names={r['name'] for r in states}
    # Older captures persisted invalid intersections; current builds reject them before commit.
    failures={'empty','again','failedOpen'} if mode in ('wide','narrow') and 'commonOpen' not in names else set()
    if mode in ('wide','narrow') and not failures:
        assert {'commonRepair','commonUndo','commonRedo','commonReset','commonOpen'} <= names
    assert len(names)==len(states) and {r['name'] for r in states if r['error']}==failures
    assert set(g[mode])==set(g[mode+'/native'])==names-failures
    assert sum(r['command'] is not None for r in log)==dict(plate=16,other=17,wide=10,narrow=10)[mode]
    revision=0
    for row,step in zip(states,log):
        name=row['name']
        assert step['name']==name and step['error']==row['error'] and step['volume']==row['volume']
        assert len(row['frames'])==len(step['frames'])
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
        for field in ('axes','pose','bounds_mm','centroid_mm','volume_mm3','faces'):
            assert g[mode][name][field]==g[mode+'/native'][name][field]
    signatures={r['name']:r['signature'] for r in states}
    for left,right,equal in [('keyRestore','keyReorder',True),('keyUndo','keyWide',True),
            ('restored','renamed',True),('restored','suppressed',False),('after','revert',True),
            ('larger','moved',False),('window','shifted',False)]:
        if left in signatures:assert (signatures[left]==signatures[right])==equal
    print(mode,len(states),'states;',len(g[mode]),'successful')
assert g['planned']==[[1,0,0,0,1,0,0,0,1,128,128,0]]*4
f=load('faults/faults')
assert f['draftDownloads']==0 and f['recovered']>0
assert (f['delayedAckVolume'],f['conflictCopyVolume'],f['projectSwitchVolume'])==(600,500,700)
restart=load('restart')
assert restart['documents']==8 and restart['processes']==4 and restart['preservedPlan']
assert restart['noDebugDiameter']==12 and restart['ime']=='52mm'
assert abs(restart['volume']-7800)<.001
if (root/'firefox.json').exists():
    firefox=load('firefox')
    assert abs(firefox['volume']-7500)<.001
    print('Firefox',firefox)
if (root/'baseline.json').exists():
    for label,series in load('baseline').items():
        for case in ('plate','wide','common','long'):
            group=[r for r in series if r['name']==case]
            assert len(group)>=20
            print(label,case,'solid',stats([r['solid'] for r in group]),'round trip',stats([r['elapsed'] for r in group]))
bench=load('bench')
print('cold',bench['cold'],'startup',bench['ready'])
for name,rows,expected in [('plate',bench['rows'],(35613.241156,29613.241156)),('32 features',bench['long']['rows'],(400,500))]:
    assert len(rows)>=20
    print(name,len(rows),'input ms',stats([r['input'] for r in rows]))
    assert p95([r['input'] for r in rows])<=100
    for action,volume in zip(('change','undo'),expected):
        readings=[r[action] for r in rows]
        assert all(r['jobs']==1 and abs(r['volume']-volume)<.001 for r in readings)
        assert p95([r['time'] for r in readings])<=500 and p95([r['save'] for r in readings])<=750
        print(action,{k:stats([r[k] for r in readings]) for k in ('time','save','dispatch','worker','validation','solid','mesh','packet','encoding','decode','afterReply')})
print('rapid',bench['rapid'],'large',bench['large'])
assert 1<=bench['rapid']['jobs']<=10 and abs(bench['rapid']['volume']-32613.241156)<.001
points=load('soak')['checkpoints']
assert points[0]['cycle']==0 and points[-1]['cycle']>=1000
assert all(p['active'] is None and int(p['undo'])==int(p['redo'])==0 for p in points)
assert points[-1]['jobs']-points[0]['jobs']==6*points[-1]['cycle']
assert [p['cycle'] for p in points]==list(range(0,points[-1]['cycle']+1,100))
assert all(p['entries']==1 and p['inactive']==0 and p['resident']==points[0]['resident'] for p in points)
for key in ('jobs','bytes','allocations','resident','entries','capacity','heap'):
    print(key,'→'.join(str(p[key]) for p in points))
history=load('history')['checkpoints']
assert history[-1]['cycle']>=1000
assert [p['cycle'] for p in history]==list(range(0,history[-1]['cycle']+1,100))
assert all(p['active'] is None and (p['undo'],p['redo'])==('64','0') for p in history)
assert history[-1]['jobs']-history[0]['jobs']==history[-1]['cycle']
assert all(p['entries']==2 and p['resident']==history[0]['resident'] and
           p['inactive']==history[0]['inactive'] for p in history)
for series in (points,history):
    assert all(p['capacity']==series[0]['capacity'] for p in series)
    # Compare windows at equivalent states; isolated pending allocations can settle.
    for metric in ('bytes','allocations'):
        start=median(p[metric] for p in series[:3])
        end=median(p[metric] for p in series[-3:])
        assert 0<end<=1.01*start,(metric,start,end)
for key in ('jobs','bytes','allocations','resident','entries','capacity','heap'):
    print('full history',key,'→'.join(str(p[key]) for p in history))
