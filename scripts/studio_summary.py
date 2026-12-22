"""Offline, no dependencies. Median / nearest-rank p95."""
import json, sys, statistics, math
from pathlib import Path
def stats(seq):
    a=sorted(seq)
    return (len(a),round(statistics.median(a),2),round(a[math.ceil(.95*len(a))-1],2))

folder=Path(sys.argv[1])
def load(f): return json.loads(f.read_text())
for file in sorted(folder.rglob('view.json')):
    v=load(file)
    print(file.parent.name,v['adapter'])
    for row in v['traces']:
        times=row['times'][0]
        assert len(times)>70
        print('multi',row['multi'],'meter',row['meter'],row.get('gesture','orbit'),'ms',stats(b-a for a,b in zip(times,times[1:])))
    for name in ['legacy','Fast','Balanced','High','fine']:
        if name in v:
            print(name,[v[name].get(k) for k in ['pixels','samples','triangles','uploadMs','submitMs']])
for file in sorted(folder.rglob('bench*.json')):
    data=load(file)
    for key,series in [('plate',data),('long',data.get('long'))]:
        if isinstance(series,dict) and 'rows' in series:
            print(file.name,key,series.get('cold'),stats(row['input'] for row in series['rows']))
            for action in ['change','undo']:
                print(action,{field:stats(row[action][field] for row in series['rows']) for field in ['time','save','worker','solid','mesh','afterReply']})
for file in sorted(folder.rglob('actions.json')):
    print(file.parent.name,load(file))
