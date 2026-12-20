"""Run from repo root. Inputs: browser.mjs JSON and release static tree."""
import gzip, json, statistics, math, sys
from pathlib import Path
e=Path('docs/m0/evidence')
def sizes(p):
    b=p.read_bytes()
    return len(b),len(gzip.compress(b,compresslevel=9,mtime=0))

if Path('dist').is_dir():
    payload={}
    for build in ['shell','a','b','cad']:
        root=Path('dist')/build
        payload[build]={str(f.relative_to(root)):sizes(f) for f in sorted(root.rglob('*')) if f.suffix in ['.js','.wasm','.html']}
    (e/'payload.json').write_text(json.dumps(payload,indent=2))
else:
    payload=json.loads((e/'payload.json').read_text())
def fmt(values):
    values=sorted(values)
    return f'{statistics.median(values):.2f} / {values[math.ceil(.95*len(values))-1]:.2f}'
print('# Release measurements\n\nRaw / gzip-9 bytes per file summed, no cache or shared-shell subtraction.\n')
print('|Build|WASM|JS + HTML|Total|With CAD|\n|---|---:|---:|---:|---:|')
def size(*groups):
    return ' / '.join(str(sum(v[i] for group in groups for v in group)) for i in [0,1])
for k,files in payload.items():
    a,b=([v for p,v in files.items() if p.endswith('wasm')==wanted] for wanted in [True,False])
    print('|',k,'|',size(a),'|',size(b),'|',size(a,b),'|',size(a,b,payload['cad'].values()) if k in ['a','b'] else '—','|')
for k in 'ab':
    d=json.loads((e/(k+'.json')).read_text())
    assert not d['errors'] and len(d['startup'])==5
    print(f'\n## {k.upper()} · median / nearest-rank p95, ms\n')
    print('|Startup|UI|worker|fixed|live|\n|---|---:|---:|---:|---:|')
    print('|5 navigations|','|'.join(fmt([s[name] for s in d['startup']]) for name in ['ui','worker','fixed','live']),'|')
    fields='validation solid mesh packet transfer upload submit preview debounce'.split()
    print('\n|Edits|'+'|'.join(fields)+'|\n|---|'+'---:|'*len(fields))
    for model in ['nuc7','nuc8']:
        edits=[i for i in d['edits'] if not i['warmup'] and i['model']==model]
        assert len(edits)==30
        print('|',model,'|','|'.join(fmt([x[name] for x in edits]) for name in fields),'|')
    print('\n|Triangles|Orbit intervals|ms|>50 ms|Pick|Idle draws/s|\n|---:|---:|---:|---:|---:|---:|')
    for scene in d['scenes']:
        samples=sum(scene['intervals'],[])
        print('|',scene['triangles'],'|',len(samples),'|',fmt(samples),'|',sum(t>50 for t in samples),'|',fmt(scene['selection']),'|',scene['idle'],'|')
    print('\n|Memory (bytes)|UI capacity|CAD capacity|JS heap|\n|---|---:|---:|---:|')
    for key in ['baseline','10','100','cleanup','restart']:
        print('|',key,'|','|'.join(map(str,d['memory'][key].values())),'|')
    print('\n|Model|Export|ms|bytes|\n|---|---|---:|---:|')
    for row in d['exports']:
        print('|{model}|{ext}|{ms:.2f}|{bytes}|'.format(**row))
