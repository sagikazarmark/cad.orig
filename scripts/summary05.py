"""Summarize one browser bundle, retaining individual backend and size groups."""
import json
import math
from pathlib import Path
from statistics import median
import sys

data = json.loads(Path(sys.argv[1]).read_text())


def stats(values):
    a = sorted(v for v in values if v is not None)
    if not a:
        return "—"
    return f"{median(a):.2f} / {a[math.ceil(.95*len(a))-1]:.2f}"


print("Median / nearest-rank p95, milliseconds. See benchmarks.md for sample sizes and caveats.")
print("\n|Build|Bytes|Gzip-9|Cold submit|Warm submit|Cold pixel check|Edit incl. input|")
print("|---|---:|---:|---:|---:|---:|---:|")
for build, payload in data["payload"].items():
    raw, compressed = map(sum, zip(*payload.values()))
    runs = [r for r in data["runs"] if r["build"] == build]
    samples = [stats(r[k][field] for r in runs if k in r)
               for k, field in [('cold','submitted'), ('warm','submitted'), ('cold','visibleCheckMs')]]
    samples.append(stats(e['msIncludingInput'] for r in runs for e in r.get('edits',[]) if not e['warmup']))
    print('', build, raw, compressed, *samples, '', sep='|')

print("\n|Build|Dispatch → submit|Build → receipt|Encoding|Transfer|Decode|Worker bytes after edits|")
print("|---|---:|---:|---:|---:|---:|---:|")
for r in data["runs"]:
    edits = [e for e in r.get("edits", []) if not e["warmup"]]
    if not edits:
        continue
    dispatch = stats(e["frame"]["submitted"] - e["engine"]["start"] for e in edits)
    phases = [stats(e["engine"].get(key) for e in edits)
              for key in ["build", "encoding", "transfer", "decode"]]
    print("", r["build"], dispatch, *phases, edits[-1]["engine"].get("capacity", "—"), "", sep="|")

print("\n|Build|Scene|Triangles|Orbit (n)|Intervals|Submit|Pick only|Click to submit|Idle draws/500 ms|Replacement upload|Bytes|")
print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
for r in data["runs"]:
    for s in r.get("scenes", []):
        if "intervals" not in s:
            continue
        repl = s.get("replacement",s["initial"])
        hit = [c for c in s["clicks"] if c['select']]
        print('', r['build'],s['mode'],repl.get('triangles',s['target']),len(s['intervals']),
              stats(s['intervals']),stats(s['submissions']),stats(c.get('pick') for c in hit),
              stats(c['ms'] for c in hit),s['idleDraws'],round(repl.get('uploadMs',0),2),repl.get('bytes','—'),'',sep='|')
for r in data["runs"]:
    if "linked" in r:
        times = stats(max(s['submitMs']) for s in r["linked"]["samples"] if s["select"])
        print(f"\n* {r['build']} click to all three submissions: {times} ms.")
    if r.get("scenes"):
        intervals = [t for s in r["scenes"] for t in s.get("intervals", [])]
        print(f"\n* {r['build']} intervals over 50 ms across its scenes: "
              f"{sum(t > 50 for t in intervals)} of {len(intervals)}.")
    if r.get("failure"):
        print(f"\n* {r['build']} trial {r['trial']}: {r['failure']}")
