"""Summarize private serial runs, preserving each pair and each endpoint."""
import json
import hashlib
import math
from pathlib import Path
from statistics import median
import sys


def p95(values):
    return sorted(values)[math.ceil(.95*len(values))-1]


def check_runs(root,expected):
    lines=[line.split() for line in (root/"runs").read_text().splitlines()]
    assert len(lines)==2*len(expected)
    assert sorted(row[1] for row in lines[::2])==sorted(expected)
    failed=False
    for a,b in zip(lines[::2],lines[1::2]):
        assert a[1]==b[1] and a[2]=="start" and a[0]<=b[0]
        if int(b[2]):
            failed=True
            print("HOLD",b[1],"exit",b[2])
    return failed


def coverage(rows):
    """Conservative supplement to the frozen checker; investigate even warmup."""
    first=rows[0]
    hour=first["mode"]=="hour"
    if not hour and first["mode"]!="stress":
        return []
    alerts=[]
    if hour:
        fraction=sum(r["activeMs"] for r in rows[1:-1])/(rows[-1]["time"]-first["time"])
        if not .95<=fraction<=1.001:
            alerts.append(("activity fraction",fraction))
    for prev,r in zip(rows,rows[1:]):
        delta=[b-a for a,b in zip(prev["draws"],r["draws"])]
        if hour and r["phase"]=="churn":
            if not all(.75*r["actions"]<=n<=r["actions"]+2 for n in delta):
                alerts.append(("linked submissions",r["n"],delta))
        if not hour and "delta" in r:
            count=r["n"]-prev["n"]
            if r["time"]-prev["time"]<count or max(delta)>count*2+2:
                alerts.append(("batch cadence",r["phase"],r["n"],delta))
    for group,key in [("heap","usedSize"),("heap","embedderHeapUsedSize"),
                      ("heap","backingStorageSize"),("dom","nodes"),
                      ("dom","jsEventListeners"),(None,"wasm")]:
        values=[(r[group] if group else r)[key] for r in rows]
        peak=max(values)
        if peak>values[0]*2:
            alerts.append(("peak",key,values.index(peak),peak))
        limit=values[0]*(1 if group!="heap" else 1.01)
        compare=[(i,x) for i,x in enumerate(values) if not hour or rows[i]["phase"] in ("idle","complete")]
        high=[(i,x) for i,x in compare if x>limit]
        if high:
            alerts.append(("above start",key,values[0],"first",high[0],"last",high[-1],
                           "count",len(high),"end",values[-1]))
    return alerts


def standalone(root):
    names=["smoke","motion","stress","natural","hour"]
    failed=check_runs(root,["wgpu","reference",*names,*[name+"-check" for name in names],
                     *[f"{name}{n}" for name in ("scale","occlusion") for n in range(1,4)]])
    rev,bundle=(root/"identity").read_text().split()
    hashes={Path(path).name:sha for sha,path in (line.split(maxsplit=1)
            for line in (root/"traces").read_text().splitlines())}
    assert len(hashes)==len(names)
    for name in names:
        trace=root/(name+".jsonl")
        assert hashlib.sha256(trace.read_bytes()).hexdigest()==hashes[trace.name]
        rows=[json.loads(line) for line in trace.read_text().splitlines()]
        assert rows[-1]["phase"]=="complete"
        assert rows[0]["schema"] in (4,5)
        assert all(r["schema"]==rows[0]["schema"] and r["mode"]==("stress" if name=="natural" else name) for r in rows)
        assert all((r["revision"],r["bundle"],r["gc"])==(rev,bundle,name!="natural") for r in rows)
        print(name,len(rows),"elapsed s",round((rows[-1]["time"]-rows[0]["time"])/1000,3))
        for issue in coverage(rows):
            print("HOLD",name,issue)
            failed=True
        for r in rows:
            if r["phase"]!="wheel":
                continue
            events,times=r["events"],r["times"][0]
            gaps=[b-a for a,b in zip(times,times[1:])]
            print("wheel",r["hz"],"inputs/submits",len(events),len(times),
                  "first/median/p95/worst ms",*[round(v,3) for v in
                  (times[0]-events[0],median(gaps),p95(gaps),max(gaps))])
        for phase in dict.fromkeys(r["phase"] for r in rows):
            block=[r for r in rows if r["phase"]==phase]
            if len(block)<2 or phase=="wheel":
                continue
            a,b=block[0],block[-1]
            intervals=[(prev,r) for prev,r in zip(rows,rows[1:]) if r["phase"]==phase]
            draws=[sum(r["draws"][i]-prev["draws"][i] for prev,r in intervals) for i in range(3)]
            print(phase,sum(r["actions"] for r in block) if name=="hour" else b["n"],"draws",draws,
                  "uploads",b["uploads"]-a["uploads"],"contexts",b["created"]-a["created"])
            for key,field in [("heap","usedSize"),("heap","embedderHeapUsedSize"),
                              ("heap","backingStorageSize"),("dom","nodes"),
                              ("dom","jsEventListeners"),(None,"wasm")]:
                values=[(r[key] if key else r)[field] for r in block]
                print(" ",field,"first/second/last/max",values[0],values[1],values[-1],max(values))
    return failed


def studio(root):
    failed=check_runs(root,["preview","assembly",*[f"{n}-{side}-motion" for n in (1,2)
               for side in ("base","candidate")],*[f"{n}-{side}-{test}" for n in range(1,7)
               for side in ("base","candidate") for test in ("picks","bench")]])
    for n in range(1,7):
        samples=[]
        for side in ("base","candidate"):
            project=root/f"{n}-{side}"
            picks=json.loads((project/"picks.json").read_text())["samples"]
            edits=json.loads((project/"bench.json").read_text())["samples"]
            series={k:[p[k] for p in picks] for k in ("pick","toAll")}
            for row in edits:
                series.setdefault(row["action"],[]).append(row["ms"])
                if row["action"]=="width":
                    for field in ("dispatch","worker","mesh","solid","uploads"):
                        series.setdefault("width."+field,[]).append(row[field])
                    series.setdefault("width.remainder",[]).append(row["ms"]-row["worker"]-row["dispatch"])
            samples.append(series)
        assert samples[0].keys()==samples[1].keys()
        for key in samples[0]:
            a,b=[s[key] for s in samples]
            assert len(a)==len(b)==20,(key,len(a),len(b))
            ma,mb,pa,pb=median(a),median(b),p95(a),p95(b)
            print(n,"AB" if n%2 else "BA",key,"base/candidate median,p95",
                  *[round(v,3) for v in (ma,mb,pa,pb)],
                  "investigate" if mb>1.10*ma or pb>1.10*pa else "")
    for mode in ("preview","assembly"):
        data=json.loads((root/(mode+".json")).read_text())
        assert not data["errors"] and data["mode"]==mode
        checkpoints=data["checkpoints"]
        assert [x["cycle"] for x in checkpoints]==list(range(0,1501,100))
        for key in ("bytes","allocations","live","created","displayBytes","capacity",
                    "entries","resident","target","usedSize","nodes","jsEventListeners"):
            print(mode,key,"0/500/1000/1500",*[x[key] for x in checkpoints[::5]])
    return failed


if __name__=="__main__":
    if not __debug__:
        sys.exit("Enable assertions")
    sys.exit(int({"standalone":standalone,"studio":studio}[sys.argv[1]](Path(sys.argv[2]))))
