"""Reproduce the private handoff from tracked projects in a fresh directory."""
from hashlib import sha256
from pathlib import Path
import os
import shutil
import subprocess
import sys
from zipfile import ZipFile
from fixtures55 import make

root=Path(sys.argv[1])
root.mkdir(exist_ok=True,parents=True)
assert not list(root.iterdir()), "Use a fresh destination"
cad=Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"
for name in ("a1","edited","small"):
    source=Path(f"examples/prepare-{name}.cadproject.json")
    shutil.copyfile(source,root/source.name)
    args=["--all"] if name=="small" else ["--plate","1"]
    subprocess.run([cad,"prepare","export",source,*args,"--out",root/name],check=True,stdout=subprocess.DEVNULL)
with ZipFile(root/"small/plates.zip") as z:
    for name in ("plate-001.3mf","plate-002.3mf"):
        (root/"small"/name).write_bytes(z.read(name))
for mode in ("shared","distinct","baked"):
    (root/(mode+".3mf")).write_bytes(make(mode))
lines=[f"{sha256(p.read_bytes()).hexdigest()}  {p.relative_to(root)}\n" for p in sorted(root.rglob("*")) if p.is_file()]
(root/"SHA256SUMS").write_text("".join(lines))
print(root)
