"""Private synthetic evidence only. No recursive archive of a browser directory."""
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import json, sys, re, subprocess

assert __debug__
root,archive=map(Path,sys.argv[1:])
subprocess.run([sys.executable,'scripts/summary62.py',root],check=True)
files={}
def add(path):
    p=root/path
    assert not p.is_symlink() and p.resolve().is_relative_to(root.resolve())
    files['evidence/'+path]=p.read_bytes()
for mode in ('plate','other','wide','narrow'):
    add(f'{mode}/parity.json')
    add(f'{mode}/{mode}.log.json')
    for row in json.loads((root/mode/'parity.json').read_text()):
        state=row['name']
        assert re.fullmatch('[a-zA-Z]+',state)
        add(f'{mode}/{state}.json')
        if not row['error']:
            for sub in ('','native/'):
                for ext in ('step','stl','3mf'):
                    add(f'{mode}/{sub}{state}.{ext}')
for mode in ('wide','narrow'):
    add(mode+'/failed.cadproject.json')
    for shot in ('creation','shared','failure','recovery'):add(f'{mode}/{shot}.png')
for name in ('caseOpen','windowOpen','bracketOpen'):
    add(f'other/{name}.png')
    add(f'other/{name}.cadproject.json')
for name in ('planned','stale','equal','reviewed'):
    add(f'plate/{name}.cadproject.json')
for name in ('planned','reviewed'):add(f'plate/native/{name}.3mf')
for path in ('plate/plate.cadproject.json','plate/planned.3mf','plate/reviewed.3mf',
             'plate/blank.png','plate/plate.png','faults/faults.json','faults/rescue.cadproject.json',
             'bench.json','soak.json','history.json','geometry.json','restart.json'):
    add(path)
for path in ['firefox.json','baseline.json','gates.txt']:
    if (root/path).exists():add(path)
for script in ('verify1.py','read62.py','summary62.py','replay62.py','editor62.mjs','measure62.mjs','firefox62.mjs','storage62.mjs','browser05.mjs'):
    files['scripts/'+script]=Path('scripts',script).read_bytes()
for doc in ('plan','editor','transactions','testing','measurements','tutorial','decision','handoff','upstream/issues'):
    path='docs/m6.2/'+doc+'.md'
    files[path]=Path(path).read_text().replace('](evidence','](../../evidence').encode()
files['docs/m6.2/upstream/alias.rs']=Path('docs/m6.2/upstream/alias.rs').read_bytes()
files['README.txt']=b"""Part Studio M6.2 | Private synthetic evidence, no binaries

Extract locally into a fresh directory. From its root:
  sha256sum -c SHA256SUMS
  python3 scripts/summary62.py evidence
  python3 scripts/read62.py evidence --compare

First two commands need coreutils and Python 3.13 only. The last requires
cadquery-ocp-novtk==8.0.1.1.0 and lib3mf==2.5.0. Keep assertions enabled.
For fresh command replay use just editor-readers with a disposable copy
of evidence from a matching built checkout. See docs/m6.2/testing.md.
Links to earlier milestones and repository files need that checkout.

plate/ and other/ start from blank. wide/ and narrow/ start from fixtures.
Each *.log.json row names the corresponding .json Design. Null command
starts a new session. Other rows contain the accepted command. STEP is
local, STL and 3MF apply a print pose. Native reader inputs live under
native/; loose siblings are actual Chromium downloads. No manufacturing
files for failed results. Do not distribute or print.
"""
for path,data in files.items():
    if not path.endswith(('.png','.3mf','.stl')):
        assert not any(token in data for token in (b'/home/',b'/dev/shm/',b'/Users/',b'/nix/store/',b'ghp_',b'github_pat_')),path
files['SHA256SUMS']=''.join(f'{sha256(data).hexdigest()}  {name}\n' for name,data in sorted(files.items())).encode()
with ZipFile(archive,'x',ZIP_DEFLATED) as z:
    for name,data in sorted(files.items()):z.writestr(name,data)
print(len(files),'files',archive.stat().st_size,'bytes',sha256(archive.read_bytes()).hexdigest())
