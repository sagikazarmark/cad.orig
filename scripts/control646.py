"""Stage bounded retention probes beside an existing standalone build.

Copy test modules only. Never change the frozen source, viewer or browser profile.
"""
from pathlib import Path
import shutil
import sys

root=Path(sys.argv[1]).resolve()
out=root/"control646"
out.mkdir()
for module in ("browser.mjs","qualification.mjs","measure.mjs"):
    shutil.copyfile(root/"tests"/module,out/module)
path=out/"measure.mjs"
text=path.read_text()
assert text.count("probe.draws.push(end);")==1
path.write_text(text.replace("probe.draws.push(end);","probe.draws[0]=end;"))
path=out/"qualification.mjs"
text=path.read_text()
assert text.count("draws:q.draws,wasm:")==1
path.write_text(text.replace("draws:q.draws,wasm:","draws:q.draws,retainedTimes:probe.draws.length,wasm:"))
