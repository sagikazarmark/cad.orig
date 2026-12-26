"""Reconcile raw M6.46 host pairs, timing outliers and retention checkpoints."""
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
from statistics import median
import sys

from results646 import p95


ORDER = ["load", "draft", "move", "swap", "fit", "frame", "return", "fork", "STEP",
         "fork move", "recover", "add", "width", "device", "remove", "coupon", "coupon ZIP", "field"]
COUNTERS = ("builds", "hits", "misses", "uploads")


def load_pair(directory, extended=False):
    picks, bench = (json.loads((directory / f"{stem}.json").read_bytes()) for stem in ("picks", "bench"))
    assert picks["browser"] == bench["browser"] and bench["mode"] == "bench"
    assert picks["device"]["adapter"] == bench["display"]["adapter"]
    assert all(device["dpr"] == 1 and not device["navigatorGPU"]
               for device in (picks["device"], bench["display"]))
    assert len(picks["samples"]) == 20
    assert [row["action"] for row in bench["samples"]] == ORDER*20
    series = defaultdict(list)
    identities = []
    counters = []
    for row in picks["samples"]:
        identities.append(row["hit"])
        assert len(row["submit"]) == 3
        for label in ("pick", "toAll"):
            series[label].append(row[label])
        for label, value in zip(("main", "top", "front"), row["submit"]):
            series[f"pick.{label}"].append(value)
    for row in bench["samples"]:
        action = row["action"]
        series[action].append(row["ms"])
        if action in ("draft", "STEP", "coupon ZIP"):
            continue
        counters.append(tuple(row[key] for key in COUNTERS))
        if action in ("move", "swap", "return", "fork", "fork move", "recover", "add", "remove", "field"):
            assert counters[-1] == (0, 8, 0, 0), (directory, row)
        if action in ("width","device"):
            assert counters[-1] == (1, 8 if action=="width" else 9, 1, 5), (directory, row)
            for key in ("worker", "dispatch", "solid", "mesh"):
                series[f"{action}.{key}"].append(row[key])
            series[f"{action}.remainder"].append(row["ms"] - row["worker"] - row["dispatch"])
            if extended:
                assert row["input"]<=row["start"]<=row["received"]<=row["submitted"]
                assert row["ms"]==row["submitted"]-row["input"]
                assert row["dispatch"]==row["start"]-row["input"]
                assert row["worker"]==row["received"]-row["start"]
                for key in ("encoding","transfer","decode","upload","submit","packetBytes"):
                    series[f"{action}.{key}"].append(row[key])
                assert row["packetBytes"]>0
                # Encoding and message transfer are within the worker round trip.
                other=series[f"{action}.remainder"][-1]-sum(row[k] for k in ("decode","upload","submit"))
                assert other>=-1e-6
                series[f"{action}.other"].append(max(0,other))
    for action in ("width","device"):
        # Stage p95s need not come from the same observation. Retain the
        # dispatch, worker and residual of the actual p95 sample as well.
        index=sorted(range(20),key=series[action].__getitem__)[18]
        print(directory.name,action,"p95 trial",index+1,"total/dispatch/worker/remainder",
              *(round(series[action+suffix][index],3) for suffix in ("",".dispatch",".worker",".remainder")))
        if extended:
            print(directory.name,action,"same trial encoding/transfer/decode/upload/submit/other/packetBytes",
                  *(round(series[f"{action}.{key}"][index],3)
                    for key in ("encoding","transfer","decode","upload","submit","other","packetBytes")))
    for key, values in series.items():
        assert len(values) == 20 and all(math.isfinite(x) and x >= 0 for x in values), (directory,key)
    assets = (directory/"assets").read_text().splitlines()
    assert assets and [a.split(maxsplit=1)[1]+": OK" for a in assets] == (directory/"verified").read_text().splitlines()
    setup = (picks["browser"],picks["device"],bench["display"],bench["args"],bench["cpu"])
    return series, (setup,identities,counters), assets


def verify_assets(directory, files, receipts, fixture=None):
    paths = []
    for line in files.splitlines():
        sha,name = line.split(maxsplit=1)
        paths.append(name)
        path = Path(name)
        if path.is_absolute() or name.startswith("$RUN/"):
            assert fixture and path.name==fixture.name
            path = fixture
        else:
            assert ".." not in path.parts
            path = directory/path
        assert hashlib.sha256(path.read_bytes()).hexdigest()==sha, name
    assert len(paths)==len(set(paths)) and (not fixture or paths[-1].endswith("/"+fixture.name))
    assert [p+": OK" for p in paths]==receipts.splitlines()
    # Release timings exercise generators and placements. The counted
    # retention runs both start in the opt-in solid editor.
    prefix, app = ("counted","cad-studio") if fixture else ("dist","customizer")
    expected = {p.relative_to(directory).as_posix() for part in ("cad",app)
                for p in (directory/prefix/part).rglob("*") if p.is_file()}
    for file in (f"{app}/{app}.js", f"{app}/{app}_bg.wasm", f"{app}/engine-worker.js",
                 "cad/cad_worker.js", "cad/cad_worker_bg.wasm"):
        assert f"{prefix}/{file}" in expected, file
    assert expected and set(paths[:len(paths)-int(bool(fixture))])==expected


def pairs(root,base_dir,candidate_dir,fixture):
    held = False
    runs = [line.split() for line in (root/"runs").read_text().splitlines()]
    names = []
    assets = {}
    control = None
    results = defaultdict(list)
    original = Path(__file__).with_name("gestures3.mjs").read_bytes()
    variant = original.replace(b"const rounds = smoke ? 3 : 30;", b"const rounds = smoke ? 3 : 40;")
    assert original!=variant
    extended=(root/"1-base/bench-source.mjs").exists()
    if extended:
        variant=variant.replace(b"    t.commitMs = Math.max",
            b"    t.accepted = current.frames.map(({revision,submitted}) => ({revision,submitted}));\n    t.commitMs = Math.max")
        benchmark=Path(__file__).with_name("subrack4.mjs").read_bytes().replace(b"      mesh:e.timings.mesh,",
            b"      input,start:e.start,received:e.received,submitted:f.submitted,encoding:e.encoding,transfer:e.transfer,decode:e.decode,packetBytes:e.bytes,upload:f.uploadMs,submit:f.submitMs,\n      mesh:e.timings.mesh,")
    for i in range(1,7):
        order = ["base","candidate"] if i%2 else ["candidate","base"]
        data = {}
        for side in order:
            prefix = f"{i}-{side}"
            names.extend(prefix+"-"+test for test in (["picks","bench","motion"] if i<=2 else ["picks","bench"]))
            if extended:
                assert (root/prefix/"bench-source.mjs").read_bytes()==benchmark
            data[side], identity, records = load_pair(root/prefix,extended)
            if control is None:
                control = identity
            assert identity == control, f"{prefix} setup, pick or cache mismatch"
            if i<=2:
                assert (root/prefix/"motion-source").read_text().strip()==hashlib.sha256(variant).hexdigest()
            if side not in assets:
                directory = base_dir if side=="base" else candidate_dir
                verify_assets(directory,"\n".join(records),(root/prefix/"verified").read_text())
            assert assets.setdefault(side,records) == records, f"{prefix} changed assets"
        for key, base in data["base"].items():
            trial = data["candidate"][key]
            if key.endswith(".packetBytes"):
                assert trial==base
                print("matched packet bytes",i,key,min(base),max(base))
                continue
            for stat in (median,p95):
                a,b = stat(base),stat(trial)
                results[key,stat.__name__].append((a,b))
                if b > a*1.10:
                    held = True
                    print("review",i,key,stat.__name__,f"{a:.3f} -> {b:.3f} ms",
                          f"delta {b-a:+.3f} ms",f"{100*(b/a-1):+.1f}%" if a else "zero baseline")
    assert assets["base"] != assets["candidate"]
    verify_assets(candidate_dir,(root/"control-assets").read_text(),(root/"control-verified").read_text(),fixture)
    names.extend(["preview","assembly"])
    assert len(runs)==2*len(names)
    assert all(a[0]<=b[0] for a,b in zip(runs,runs[1:]))
    for name,start,end in zip(names,runs[::2],runs[1::2]):
        assert start[1:]==[name,"start"] and end[1:]==[name,"0"],name
    print("metric,stat,median base,median candidate,median paired delta AB,BA,flags/6 (ms)")
    for (key,stat),values in results.items():
        delta = [b-a for a,b in values]
        print(key,stat,*(round(v,3) for v in (median(a for a,b in values),median(b for a,b in values),
              median(delta[::2]),median(delta[1::2]))),sum(b>1.10*a for a,b in values),sep=",")
    return held


def cycles(root):
    held = False
    for mode in ("preview", "assembly"):
        data = json.loads((root/(mode+".json")).read_text())
        assert data["mode"]==mode and not data["errors"]
        rows = data["checkpoints"]
        assert [r["cycle"] for r in rows] == list(range(0,1501,100))
        assert all(r["inFlight"]==0 and r["bytes"]>0 and r["active"] is None for r in rows)
        for i,(a,b) in enumerate(zip(rows,rows[1:])):
            expected = 100 if mode=="assembly" else (127,127,126)[i%3]
            assert b["jobs"]==a["jobs"]+40 and b["displays"]==a["displays"]+expected
        assert all((r["live"],r["created"],r["undo"],r["redo"])==(2,2,"0","1") for r in rows)
        for field in ("live","created","bytes","allocations","displayBytes","capacity",
                      "entries","resident","inactive","target","documents","nodes","jsEventListeners",
                      "usedSize","backingStorageSize","embedderHeapUsedSize"):
            vals = [r[field] for r in rows]
            assert all(math.isfinite(v) and v>=0 for v in vals)
            early, late = median(vals[5:8]), median(vals[-3:])
            review = (max(vals[-1],late)>early*1.01 or
                      (field in ("live","created","documents","jsEventListeners") and max(vals)>vals[0]) or
                      (late>early and sum(y>x for x,y in zip(vals[5:],vals[6:]))>=8))
            print(mode,field,"0/500/1000/1500/max",*vals[::5],max(vals),"500–700 / 1300–1500",early,late,
                  "review" if review else "")
            held |= review
    return held


if __name__=="__main__":
    if not __debug__ or len(sys.argv)!=5:
        sys.exit("python3 -B scripts/paired646.py PAIRS BASE CANDIDATE RAIL_FIXTURE")
    root,base,candidate,fixture = map(Path,sys.argv[1:])
    failed = pairs(root,base,candidate,fixture)
    failed |= cycles(root)
    sys.exit(int(failed))
