"""Verify extracted synthetic evidence. No network, subprocess CAD or writes."""
from hashlib import sha256
from pathlib import Path
import json,sys,subprocess,math,statistics

assert __debug__
root=Path(sys.argv[1]).resolve()
listed=set()
for line in (root/'SHA256SUMS').read_text().splitlines():
    digest,name=line.split('  ',1)
    file=root/name
    assert name not in listed and file.resolve().is_relative_to(root) and not file.is_symlink()
    assert sha256(file.read_bytes()).hexdigest()==digest,name
    listed.add(name)
assert {str(f.relative_to(root)) for f in root.rglob('*') if f.is_file()}==listed|{'SHA256SUMS'}
data=root/'evidence'
geometry='--geometry' in sys.argv
def load(name):return json.loads((data/name).read_text())
def run(script,*args):
    return subprocess.check_output([sys.executable,'-B',root/'scripts'/script,*args],cwd=root)
def stats(seq):
    values=sorted(seq)
    assert len(values)>=20
    return round(statistics.median(values),2),round(values[math.ceil(.95*len(values))-1],2)

run('summary61.py',data/'controls')
bench=load('gate-bench.json')
for name,case in [('plate',bench),('long',bench['long'])]:
    rows=case['rows']
    print(name,'input',stats(r['input'] for r in rows))
    for metric in ('time','save','worker'):
        print(name,metric,stats(r['change'][metric] for r in rows))
    assert all(r['change']['jobs']==1 and r['undo']['jobs']==1 for r in rows)
for phase in ('measured','round','rerun','context'):
    path=Path(phase)/'adapter'
    log=load(path/'adapter.log.json')
    assert log[0]['command'] is None and log[-1]['command'] is None
    for i,row in enumerate(log[1:-1]):assert row['command']['expected_revision']==i
    a=load(path/'actions.json')
    events=load(path/'events.json')
    for k in ('click','input','keydown','focusin','scroll'):
        assert a[k]==sum(e['k']==k for e in events)
    assert a['exportClicks']==sum(e['k']=='click' and e['id']=='export' for e in events)
    assert a['exportClicks']==3*a['accepted'] and not a['errors']
    if phase=='round':assert a['click']<=60 and a['scroll']<19
    for name in ('stock','feet','round','pitch','signed','wide','thick'):
        assert load(path/(name+'.json'))==load('measured/adapter/'+name+'.json'),(phase,name)
    slotted=phase in ('rerun','context')
    assert load(path/'reopened.json')==load(path/('slots.json' if slotted else 'thick.json'))
    assert abs(log[-1]['volume']-(112862.126849-(840 if slotted else 0)))<.001
    if geometry:
        run('read645.py',data/path,'prefixes','--offline')
        assert json.loads(run('adapter.py',data/path,'--offline'))==load(path/'geometry.json')
    print(phase,a)
tour=sum(load('context/adapter/tour.json'),[])
print('complete tour', {k:sum(e['k']==k for e in tour) for k in ('click','input','change','scroll','focusin','keydown')})
for k in ('edit-component','fork-edit','preview-component','confirm-component'):
    assert sum(e['id']==k and e['k']=='click' for e in tour)==1
for k in ('Duplicate','Undo'):
    poses=load('rerun/poses.json')
    assert all(r[k]['cache']['solid_builds']==0 for r in poses)
    print(k,stats(r[k]['time'] for r in poses))
if geometry:
    run('snapshot63.py',data/'rerun/adapter','--offline')
    assert json.loads(run('profiles64.py',data/'rerun/profiles','--offline'))==load('rerun/profiles/geometry.json')
    run('read62.py',data/'checks','--compare')
    assert json.loads(run('read645.py',data/'context/adapter','nuc','--offline'))==load('context/adapter/validation.json')
for task in ('holes','vesa','ear','hex','carrier','rail','case'):
    path=Path('final')/task
    log=load(path/'rack.log.json')
    report=load(path/'validation.json')
    assert load(path/'redo.json')==load(path/'reopened.json')==load(path/'part.json')
    assert all(abs(report[r['name']]['volume_mm3']-r['volume'])<.001 for r in log)
    assert len(log)==load(path/'friction.json')['states']
    events=sum(load(path/'tour.json'),[])
    assert sum(e['k']=='click' and e['id']=='export' for e in events)==3*(len(log)+(task=='rail'))
    if geometry:assert json.loads(run('read645.py',data/path,task,'--offline'))==report
    print(task,len(log),'states',report['reopened']['volume_mm3'],'mm3')
assert load('context-check.json')['child']['translation']==[85,30,-1]
conflict=load('conflict.json')
assert not conflict['errors'] and abs(conflict['winner']-conflict['copy']-2340)<.001
assert conflict['stalePlan']==['confirm','undo']
assert not load('recovery.json')['errors'] and len(load('recovery.json')['recovered'])==3
assert not load('rerun/drafts.json')['errors']
assert not load('checks/faults/faults.json')['draftDownloads']
for mode in ('preview','assembly'):
    record=load(f'retained-{mode}.json')
    samples=record['checkpoints']
    assert not record['errors'] and samples[-1]['cycle']==1000
    assert all(not c['inFlight'] and c['active'] is None for c in samples)
    for k in ('bytes','allocations','capacity','displayBytes','live','created','resident','target','nodes','jsEventListeners','usedSize'):
        a,b=samples[0][k],samples[-1][k]
        print(mode,k,a,b,'review' if b>a*1.01 else '')
    repeat=load(f'extended-{mode}.json')
    extended=repeat['checkpoints']
    assert not repeat['errors'] and extended[-1]['cycle']==1500
    for series in (samples,extended):
        assert [c['cycle'] for c in series]==list(range(0,series[-1]['cycle']+1,100))
        assert all(c['active'] is None and not c['inFlight'] and c['live']==c['created']==2 for c in series)
        for field in ('bytes','allocations','resident','entries','capacity','target','displayBytes','nodes','jsEventListeners'):
            assert max(c[field] for c in series)<=1.01*series[0][field],(mode,field)
    print('repeat after 500',mode,extended[5]['usedSize'],extended[-1]['usedSize'])
for folder in ('stress/gl','stress/gpu','accelerated/stress'):
    rows=load(f'{folder}/targets.json')['rows']
    assert {r['dpr'] for r in rows}=={1,1.5,2}
    for dpr in (1,1.5,2):
        readings={r['label']:r['f'][0] for r in rows if r['dpr']==dpr}
        assert readings['high']['samples']==4 and readings['high']['targetBytes']*2<=320*1024**2
        assert readings['directional']['targetBytes']==readings['maximum']['targetBytes']+4194304
        assert readings['maximum']['pixels']==[1500*dpr,1000*dpr]
    for r in rows:
        if r['label']=='three':assert len(r['f'])==3 and sum(2*f['targetBytes'] for f in r['f'])<=512*1024**2
        if r['label']=='maximum' and r['dpr']==2:
            assert r['f'][0]['pixels']==[3000,2000] and r['f'][0]['samples']==4
for backend in ('gl','gpu'):
    for phase in ('original','after'):
        view=load(f'{phase}/{backend}/view.json')
        print(view['adapter'])
        for trace in view['traces']:
            times=trace['times'][0]
            print(phase,backend,trace['gesture'],len(trace['times']),trace['meter'],stats(b-a for a,b in zip(times,times[1:])))
for build in ('accelerated/baseline','accelerated/release','accelerated/high','retina-motion/baseline','retina-motion/review'):
    view=load(f'{build}/view.json')
    print(build,view['adapter'])
    for trace in view['traces']:
        times=trace['times'][0]
        print(trace['gesture'],len(trace['times']),trace['meter'],stats(b-a for a,b in zip(times,times[1:])))
for label in ('Legacy','AA only','Scale only','Light only','Key shadows','Fast','High'):
    a,b=[(data/f'compare-final/{label}-{i}.png').read_bytes() for i in range(2)]
    assert (a==b)==(label=='Legacy')
print('Verified',len(listed),'files; independent geometry:',geometry)
