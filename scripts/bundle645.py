"""Pack an isolated synthetic run. Reject unrelated paths and refuse overwrite."""
from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile,ZipInfo,ZIP_DEFLATED
from io import BytesIO
import re,sys,json,subprocess
assert __debug__
src,out=map(Path,sys.argv[1:])
files={}
def add(p,name):
    assert p.is_file() and not p.is_symlink() and name not in files
    if name.startswith('evidence/'):
        assert p.resolve().is_relative_to(src.resolve())
    assert re.fullmatch(r'[A-Za-z0-9._ /-]+',name) and '..' not in name
    content=p.read_bytes()
    if p.suffix=='.json':json.loads(content)
    if p.suffix=='.png':assert content.startswith(b'\x89PNG\r\n\x1a\n')
    if p.suffix=='.stl':assert 84+50*int.from_bytes(content[80:84],'little')==len(content)
    if p.suffix=='.step':assert content.startswith(b'ISO-10303-21;')
    check=content
    if p.suffix=='.3mf':
        with ZipFile(BytesIO(content)) as z:
            assert all(i.endswith(('.xml','.rels','.model')) for i in z.namelist()),name
            check=b''.join(z.read(i) for i in z.namelist())
    for token in [b'/home/',b'/dev/shm/',b'/Users/',b'/nix/store/',b'ghp_',b'github_pat_']:
        assert token not in check,(name,token)
    files[name]=content

for name in 'adapter.py snapshot63.py profiles64.py read645.py read62.py verify1.py offline645.py summary61.py studio_summary.py browser05.mjs editor62.mjs rack645.mjs drafts64.mjs context645.mjs conflict645.mjs recovery645.mjs cycles645.mjs retina645.mjs view625.mjs measure62.mjs measure63.mjs storage62.mjs firefox62.mjs'.split():
    add(Path('scripts')/name,'scripts/'+name)
for name in 'plan.md decision.md guide.md study.md laboratory.md holes.md schema.json upstream/issues.md'.split():
    add(Path('docs/m6.45')/name,'docs/m6.45/'+name)
for sub in ['measured/adapter','round/adapter','rerun/adapter','rerun/profiles','context/adapter',
            'checks/faults','checks/other','checks/plate','checks/wide','checks/narrow',
            'original/gl','original/gpu','after/gl','after/gpu','stress/gl','stress/gpu',
            'baseline-retina','matching-legacy','compare-final','accelerated/baseline',
            'accelerated/release','accelerated/high','accelerated/stress',
            'retina-motion/baseline','retina-motion/review']+['final/'+task for task in 'holes ear hex rail carrier case vesa'.split()]:
    folder=src/sub
    assert folder.is_dir() and not folder.is_symlink(),sub
    for p in folder.rglob('*'):
        if p.is_dir():continue
        assert p.resolve().is_relative_to(src.resolve()) and p.parent in (folder,folder/'native')
        assert p.name!='error.png' and p.suffix in ('.step','.3mf','.stl','.png','.json'),p
        add(p,'evidence/'+str(p.relative_to(src)))
for name in ['alias.txt','cap.txt','bench.json','context-check.json','rerun/drafts.json','rerun/poses.json',
             'checks/restart.json','checks/geometry.json','checks/firefox.json','retained-preview.json','retained-assembly.json',
             'gate-bench.json','extended-preview.json','extended-assembly.json','conflict.json','recovery.json',
             'before/adapter/actions.json','old/adapter/actions.json','quick/adapter/actions.json',
             'preview.json','assembly.json','preview-repeat.json','assembly-repeat.json']+[
                 'controls/'+k+'.json' for k in 'geometry limits replay diagnostics errors placement native worker'.split()]:
    add(src/name,'evidence/'+name)
# Pin the complete reviewed set of names, including native files. An
# additional screenshot, backup, or JSON file in a study must fail closed.
names=sorted(name.removeprefix('evidence/') for name in files if name.startswith('evidence/'))
assert len(names)==1920 and sha256('\n'.join(names).encode()).hexdigest()==(
    'fcd0f407385f334a4db2ccbee9963dd4d7272925873dc1d442b84ceeb9c56d53'
), 'Unexpected synthetic evidence inventory'
files['README.txt']=b"""Private synthetic evidence only. No application binaries or user inputs.
Begin with docs/m6.45/decision.md and guide.md. Links to previous milestones
use the source checkout. Keep private. No distribution or manufacturing.
From a clean extraction, with assertions enabled:
  python3 -B scripts/offline645.py .
  python3 -B scripts/offline645.py . --geometry
Geometry requires cadquery-ocp-novtk 8.0.1.1.0 and lib3mf 2.5.0.
The early interrupted runs are separate from retained-*.json.
"""
files['SOURCE.txt']=subprocess.check_output(['git','log','-1','--format=%H','--','crates','web','scripts',
    'justfile','projects/dioxus-viewport','docs/m6.45',':!docs/m6.45/archive.md'])
files['SHA256SUMS']=''.join(f'{sha256(data).hexdigest()}  {name}\n' for name,data in sorted(files.items())).encode()
with ZipFile(out,'x') as z:
    for name,data in sorted(files.items()):
        info=ZipInfo(name,(1980,1,1,0,0,0))
        info.external_attr=0o100644<<16
        z.writestr(info,data,compress_type=ZIP_DEFLATED,compresslevel=9)
print(len(files),out.stat().st_size,sha256(out.read_bytes()).hexdigest())
