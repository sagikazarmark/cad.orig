"""Merge only checked, synthetic observations. Compare actual GUI positions to Rust."""
import json
import os
from pathlib import Path
import subprocess
import sys
from check import check, compare, read, EPS
from run import CASES, INPUT, RELEASES, verify

if not __debug__:
    raise SystemExit("Require assertions")
gui, custom, dest=map(Path,sys.argv[1:])
dest.mkdir(exist_ok=True,parents=True)
observations=check(gui)
hashes={f:h for h,f in (line.split() for line in Path("docs/m5.5/evidence/SHA256SUMS").read_text().splitlines())}
cad=Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"
for app in RELEASES:
    report=observations[app]
    measured=json.loads((custom/"custom.json").read_text())[app]
    assert measured["version"]==report["version"]
    report["custom"]=measured
    for case in ("a1","edited","small1","small2"):
        small=case.startswith("small")
        name="small" if small else case
        plate=int(case[-1]) if small else 1
        model=INPUT/f"prepare-{name}.cadproject.json"
        verify(model,hashes[model.name])
        result=json.loads(subprocess.check_output([cad,"prepare","predict",model,"--plate",str(plate),"--json"]))
        prediction=result["prediction"]
        assert prediction["status"]=="no_risk_detected"
        estimate=prediction["plates"][0]["shift_mm"]
        row=report["cases"][case]
        row["matching_bed_prediction_mm"]=[round(d,6) for d in estimate]
        source,_=read(INPUT/CASES[case])
        for route in ("open","add"):
            if small:
                obs=compare(source,custom/app/(route+case+".3mf"),True,bed=150)
                assert obs==measured[case][route]
            # Compare the per-object world minima directly, without assuming
            # they obey the common shift checked by the full vertex matcher.
            actual,_=read((custom/app if small else gui/app/"gui")/(route+case+".3mf"),True,150 if small else 256)
            for a,b in zip(source,actual,strict=True):
                delta=[min(y)-min(x) for x,y in zip(zip(*a[1]),zip(*b[1]))]
                assert max(abs(u-v) for u,v in zip(delta,[*estimate,0.],strict=True))<EPS
    (dest/(app+".json")).write_text(json.dumps(report,separators=(",",":"))+"\n")
