"""Reconstruct every accepted prefix in a new CLI process. No browser interaction."""
import json, os, sys, subprocess, tempfile
from pathlib import Path

assert __debug__
cad=Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"
root=Path(sys.argv[1])
def load(file):return json.loads(file.read_text())
def run(*args,code=0):
    p=subprocess.run([cad,'--json',*args],capture_output=True,timeout=30)
    assert p.returncode==code,(args,p.stderr[-500:])
    return json.loads(p.stderr if code else p.stdout)

def verify(folder):
    result=[]
    for log in sorted(folder.glob('*.log.json')):
        for row in load(log):
            name=row['name']
            source=folder/(name+'.json')
            failure=row['error']
            with tempfile.TemporaryDirectory() as tmp:
                work=Path(tmp)
                if row['command'] is None:
                    initial=source
                    commands=[]
                else:
                    commands.append(row['command'])
                    file=work/'edits.json'
                    file.write_text(json.dumps(commands))
                    run('solid','replay',file,'--source',initial,'--out',work/'replay')
                    assert load(work/'replay/design.json')==load(source),name
                info=run('solid','explain',source)
                frames={k:v['origin_mm'] for k,v in info['frames'].items() if '.tool/' in k}
                assert len(frames)==len(row['frames']),name
                for text in row['frames']:
                    key,value=text.split(' · ')
                    assert frames[key]==json.loads(value.removesuffix(' mm')),(name,key)
                if len(frames)==4:
                    x=42 if name in ('plate','fixture','review') else 52
                    assert sorted(frames.values())==[[a,b,-1] for a in (-x,x) for b in (-22,22)]
                generated=run('generate',source,'--out',work/'job','--format','step,stl,3mf',code=int(bool(failure)))
                if failure:
                    assert generated['diagnostics'][0]['code']==failure
                    assert not list((work/'job').rglob('*'))
                else:
                    manifest=load(work/'job/manifest.json')
                    assert manifest['configuration']==load(source)
                    assert [p['id'] for p in manifest['parts']]==['root']
                    assert abs(manifest['parts'][0]['volume_mm3']-row['volume'])<.000001,name
                    out=folder/'native'
                    out.mkdir(exist_ok=True)
                    for ext in ['step','stl','3mf']:
                        (out/(name+'.'+ext)).write_bytes((work/'job/parts'/('root.'+ext)).read_bytes())
                result.append(dict(name=name,revision=len(commands),error=failure,frames=frames,
                                   signature=info['plan']['signature'],volume=row['volume']))
    assert result
    for path in folder.glob('*.cadproject.json'):
        state=path.name.split('.')[0]
        with tempfile.TemporaryDirectory() as tmp:
            dest=Path(tmp)/'extract'
            p=load(path)
            run('project','extract',path,p['active'],'--out',dest)
            expected={'failed':'again','plate':'after','planned':'after','reviewed':'revert',
                      'stale':'review','equal':'revert'}.get(state,state)
            assert load(dest/'design.json')==load(folder/(expected+'.json'))
            if p['project_version']==2:
                blocked=state in ('stale','equal')
                out=Path(tmp)/'print'
                run('prepare','export',path,'--plate','1','--accept-recentering','--out',out,code=int(blocked))
                if blocked:assert not list(out.rglob('*'))
                else:(folder/'native'/(state+'.3mf')).write_bytes((out/'plate-001.3mf').read_bytes())
    (folder/'parity.json').write_text(json.dumps(result,indent=2))
    print(folder.name,len(result),'CLI states')
for log in sorted(root.glob('*/*.log.json')):verify(log.parent)
