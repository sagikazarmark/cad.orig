"""Allowlisted synthetic evidence inputs only. No executables or user projects."""
from zipfile import ZipFile,ZIP_DEFLATED
from pathlib import Path
from tempfile import TemporaryDirectory
from hashlib import sha256
import json,re,sys,subprocess
assert __debug__
src,out=map(Path,sys.argv[1:])
files={}
def add(path,name):
    assert not path.is_symlink() and path.is_file()
    assert re.fullmatch(r'[A-Za-z0-9._/-]+',name) and '..' not in name
    assert name not in files
    data=path.read_bytes()
    if path.suffix=='.json':json.loads(data)
    if path.suffix not in ('.png','.3mf','.stl'):
        assert not any(token in data for token in (b'/home/',b'/dev/shm/',b'/Users/',b'/nix/store/',b'ghp_',b'github_pat_')),path
    files[name]=data
add(Path('docs/m6.4/schema.json'),'docs/m6.4/schema.json')
add(Path('scripts/drafts64.mjs'),'scripts/drafts64.mjs')
add(Path('scripts/summary61.py'),'scripts/summary61.py')
for k in ('geometry','limits','replay','errors','diagnostics','placement','native','worker'):
    add(src/'legacy'/(k+'.json'),'evidence/legacy/'+k+'.json')
for phase in ('m6.25','m6.3','m6.4'):
    for p in (Path('docs')/phase).rglob('*.md'):
        if p.name!='archive.md':add(p,str(p))
for name in ['adapter.py','snapshot63.py','profiles64.py','offline64.py','read62.py','verify1.py','replay62.py','studio_summary.py','view625.mjs','browser05.mjs','editor62.mjs','measure62.mjs','measure63.mjs','storage62.mjs','firefox62.mjs']:
    add(Path('scripts')/name,'scripts/'+name)
for sub in ['before/adapter','m625/adapter','m63/adapter','m64/adapter','m64/profiles','m64/webgpu',
            'before/visual','m625/visual','m64/visual','editor/plate','editor/other','editor/wide','editor/narrow','editor/faults']:
    folder=src/sub
    assert folder.is_dir(),folder
    for p in folder.rglob('*'):
        if p.is_dir():continue
        assert p.suffix in ('.png','.json','.step','.stl','.3mf') and p.name!='error.png',p
        assert p.resolve().is_relative_to(src.resolve())
        add(p,'evidence/'+str(p.relative_to(src)))
for f in ['before/bench.json','m625/bench.json','m625/history.json','m625/soak.json','m625/firefox.json',
          'm63/poses.json','m64/poses.json','m64/bench.json','m64/history.json','m64/firefox.json','m64/drafts.json',
          'editor/geometry.json','editor/restart.json','gates.json']:
    add(src/f,'evidence/'+f)
files['README.txt']=b"""Private synthetic evidence only. Keep local. No deployment, printing or distribution.
Read docs/m6.4/decision.md, then the walkthroughs. Earlier repository links
need the matching checkout. No executables, CAD worker or upstream inputs.

Extract to a fresh directory; from there, with assertions enabled:
  python3 -B scripts/offline64.py .
  python3 -B scripts/offline64.py . --geometry
The second also uses cadquery-ocp-novtk 8.0.1.1.0 and lib3mf 2.5.0.
Both verify SHA256SUMS. Optional: sha256sum --quiet -c SHA256SUMS

before = M6.2 assets. editor = repeated M6.2 scenarios. Adapter and
profiles start blank. Null commands begin a new session. For fresh CLI
replay use a separate copy with a matching built checkout. Browser files
are alongside their designs; native/ contains CLI equivalents. Geometry
reports are derived from independently read files. Keep JSON private.
"""
files['SOURCE.txt']=subprocess.check_output(['git','rev-parse','HEAD'])
files['SHA256SUMS']=''.join(f'{sha256(data).hexdigest()}  {name}\n' for name,data in sorted(files.items())).encode()
with TemporaryDirectory() as tmp:
    for name,data in files.items():
        path=Path(tmp)/name
        path.parent.mkdir(parents=True,exist_ok=True)
        path.write_bytes(data)
    subprocess.run([sys.executable,'-B',Path(tmp)/'scripts/offline64.py',tmp,'--geometry'],check=True)
if str(out)=='check':sys.exit(0)
with ZipFile(out,'x',ZIP_DEFLATED) as z:
    for name,data in sorted(files.items()):z.writestr(name,data)
print(len(files),out.stat().st_size,sha256(out.read_bytes()).hexdigest())
