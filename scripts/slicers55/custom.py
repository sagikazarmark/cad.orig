"""Separate custom 150 mm geometry check with the same verified binaries."""
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile
import time

import desktop as d
from check import compare, read
from profile import seed
from run import CASES, HERE, INPUT, RELEASES, appimage, sandbox, verify


def tour():
    d.main=d.window("^small1( - OrcaSlicer)?$")
    time.sleep(2)
    d.save("startup")
    for case in ("small1","small2"):
        for route in ("open","add"):
            d.menu(143)
            d.window("^Untitled( - OrcaSlicer)?$")
            time.sleep(.6)
            d.x("windowfocus",d.main)
            if route=="open":
                d.menu(167)
                d.dialog("^Choose one file",case)
            else:
                d.click(*( (819,198) if d.bambu else (748,191) ))
                d.dialog("^Choose one or more files",case)
            time.sleep(1.5)
            d.shot(route+case)
            d.save(route+case)


def exercise(app,tmp,out):
    version=RELEASES[app][0]
    sp.run([appimage(app),"--appimage-extract"],cwd=tmp,stdout=sp.DEVNULL,check=True)
    home=tmp/"gui"
    seed(home,app,True)
    hashes={p:h for h,p in (s.split() for s in Path("docs/m5.5/evidence/SHA256SUMS").read_text().splitlines())}
    for case in ("small1","small2"):
        dest=home/(case+".3mf")
        shutil.copyfile(INPUT/CASES[case],dest)
        verify(dest,hashes[CASES[case]])
    out.mkdir()
    sp.run(["xvfb-run","-a","-s","-screen 0 1600x1000x24 -dpi 96 -nolisten tcp",
            sys.executable,HERE/"custom.py",app,tmp,out],timeout=150,check=True)
    report={"version":version,"profile":"PS150","bed_mm":[150,150,256]}
    for case in ("small1","small2"):
        verify(INPUT/CASES[case],hashes[CASES[case]])
        source,_=read(INPUT/CASES[case])
        report[case]={route:compare(source,out/(route+case+".3mf"),True,bed=150)
                      for route in ("open","add")}
    return report


if __name__=="__main__":
    if not __debug__:raise SystemExit("Require assertions")
    if len(sys.argv)==1:
        root=Path(os.environ["RESULTS"]).resolve()
        root.mkdir(parents=True,exist_ok=False)
        report={}
        for app in RELEASES:
            with tempfile.TemporaryDirectory(dir=os.getenv("SLICER_TMP")) as tmp:
                report[app]=exercise(app,Path(tmp),root/app)
        (root/"custom.json").write_text(json.dumps(report,indent=2)+"\n")
    else:
        d.app,tmp,d.out=sys.argv[1],Path(sys.argv[2]),Path(sys.argv[3])
        d.bambu=d.app=="bambu"
        d.home=tmp/"gui"
        with (d.out/"app.log").open("w") as log:
            proc=sp.Popen(sandbox(d.app,tmp/"squashfs-root",d.home,True)+["/work/small1.3mf"],stdout=log,stderr=sp.STDOUT)
            try:tour()
            except Exception:
                d.shot("failure")
                raise
            finally:
                proc.kill()
                proc.wait()
