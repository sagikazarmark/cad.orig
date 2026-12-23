"""Reconcile every checkpoint in the frozen r27 Chromium submission traces."""
import hashlib
import json
from pathlib import Path
import sys


PHASES = dict(cancel=1000, loss=100, mount=1000, resize=1000, scene=5000, motion=10000)


def verify(rows, mode, cycles=60):
    zero = [0]*3
    expected = [("start", 0)]
    if mode in ("smoke", "motion"):
        expected.extend(("wheel", n) for n in ([30] if mode=="smoke" else [500,500,900,500,500]))
    if mode in ("smoke", "stress"):
        for phase, limit in PHASES.items():
            steps = (0,4) if mode=="smoke" else range(0,limit+1,10 if phase=="loss" else 100)
            expected.extend((phase,n) for n in steps)
    if mode == "hour":
        expected.extend((phase,n) for n,phase in enumerate(["moving","idle","churn","idle"]*cycles,1))
    expected.append(("complete",1))
    assert [(r["phase"],r["n"]) for r in rows] == expected
    assert all(r["mode"]==mode and not r["late"] and not r["errors"] for r in rows)
    assert all(len(r["draws"])==3 and all(type(v) is int for v in
               [*r["draws"],r["created"],r["uploads"]]) for r in rows)
    first = rows[0]
    assert (first["draws"],first["created"],first["uploads"]) == ([2]*3,3,27)
    for a,b in zip(rows,rows[1:]):
        phase = b["phase"]
        draws = [y-x for x,y in zip(a["draws"],b["draws"])]
        want, created = zero, 0
        if phase=="wheel":
            # One Fit per view precedes the measured main-only wheel stream.
            assert b["baseline"] == [x+1 for x in a["draws"]]
            assert b["times"][1:] == [[],[]] and b["uploadDelta"]==0
            want = [1+len(b["times"][0]),1,1]
        elif phase=="moving":
            assert b["afterRestore"] == [x+1 for x in a["draws"]]
            assert type(b["actions"]) is int and b["actions"]>0
            want = [1+b["actions"],1,1]
        elif phase=="churn":
            assert b["actions"]==60 and b["churnDeltas"]==[[1]*3]*60
            want = [60]*3
        elif phase=="idle":
            assert b["actions"]==0
        elif phase in PHASES and b["n"]:
            count = b["n"]-a["n"]
            created = {"cancel":3, "loss":count, "mount":3*count}.get(phase,0)
            want = [count]*3
            if phase=="cancel":
                want = [1]*3
            elif phase in ("loss","motion"):
                want = [count,0,0]
            elif phase=="resize":
                # This recorded fixture has one additional group per view
                # after each batch. Source attribution needs a separate probe.
                want = [count+1]*3
            assert b["delta"]==draws and b["uploadDelta"]==9*created
        assert draws==want, (phase,b["n"],draws,want)
        assert b["created"]-a["created"]==created and b["uploads"]-a["uploads"]==9*created


def receipt(read):
    # Bind sanitized evidence, including unsuccessful checker outputs, to
    # one external digest. Never execute a collector from an evidence ZIP.
    paths = ["logs/r27-"+name for name in (
        "runs","assets","collectors","source.tsv","smoke.jsonl","reverse-wgpu","reverse-reference",
        "reload.jsonl","reload","reload-check","results","sequence","headed","headed-reference","firefox",
        "visibility.jsonl","owners.jsonl","resources.jsonl","placement.jsonl","contexts.jsonl","layout.jsonl")]
    paths.extend("timed27/"+name for name in ("identity","runs","assets","traces"))
    stages = [f"{name}{i}" for i in range(1,4) for name in ("scale","occlusion")]
    stages.extend(["wgpu","reference"])
    for key in ("smoke","motion","stress","natural","hour"):
        stages.extend([key,key+"-check"])
        paths.append(f"timed27/{key}.jsonl")
    paths.extend(f"timed27/{name}.{ext}" for name in stages for ext in ("out","err"))
    return "".join(f"{hashlib.sha256(read(p)).hexdigest()}  {p}\n" for p in sorted(paths)).encode()


def check(read):
    for name in ("smoke","motion","stress","natural","hour","reload","initial"):
        path = {"reload":"logs/r27-reload.jsonl","initial":"logs/r27-smoke.jsonl"}.get(
            name, "timed27/"+name+".jsonl")
        mode = {"reload":"stress","natural":"stress","initial":"smoke"}.get(name,name)
        rows = list(map(json.loads, read(path).splitlines()))
        verify(rows,mode)
        print(name,len(rows),"checkpoints reconciled",rows[-1]["draws"])


if __name__=="__main__":
    if not __debug__ or len(sys.argv)!=2:
        sys.exit("python3 -B scripts/account646.py STAGED_ROOT")
    def read(name):
        return (Path(sys.argv[1])/name).read_bytes()
    check(read)
    print("serial receipt SHA-256",hashlib.sha256(receipt(read)).hexdigest())
