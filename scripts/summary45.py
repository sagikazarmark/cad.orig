"""Recheck aggregate observations, without browser, network or geometry inputs."""
import json
import math
from pathlib import Path
from statistics import median
import sys

if not __debug__:
    raise SystemExit("Enable assertions")
root = Path(sys.argv[1] if len(sys.argv)>1 else "docs/m4.5/evidence")
def read(name):
    return json.loads((root/(name+".json")).read_text())

geometry = read("geometry")
assert geometry["inactive_source_bytes"] > 75000
assert geometry["fork"]["solids"] == 5 and geometry["fork"]["fit"] == [2.9,6.1,3.8]
assert geometry["coupon"]["solids"] == 4 and geometry["coupon"]["fit"] == [2.8,5.9,3.6]
assert len(geometry["coupon"]["bed"]) == 4
print("Geometry: five loose-fit study solids, four nominal coupon bodies")
def report(baseline, candidate):
    a,b=read(baseline),read(candidate)
    for key in ["cpu","browser","platform","display"]:
        assert a[key]==b[key],key
    summarize(baseline,a,False)
    summarize(candidate,b,True)

def summarize(group,timing,local):
    print(group,timing["cpu"],timing["browser"],timing["display"]["adapter"])
    for case in ["small","heavy"]:
        rows=timing[case]
        assert len(rows)>=20
        if local:
            assert {"apply_ms","ack_ms","switch_ms","rebuild_ms","recovery_ms","backup","stored","db"} <= rows[0].keys()
            assert all(r["ack_ms"]>=180 and r["stored"]>=r["backup"]>0 for r in rows)
            print(case,"max ack_ms",round(max(r["ack_ms"] for r in rows),2))
        else:
            assert "download_ms" in rows[0]
            assert case=="heavy" or "apply_ms" in rows[0]
        for key in rows[0]:
            nums=sorted(row[key] for row in rows)
            assert all(math.isfinite(n) and n>=0 for n in nums)
            print(case,key,len(nums),f"{median(nums):.2f}/{nums[math.ceil(.95*len(nums))-1]:.2f}")

report("baseline","timings")
if (root/"quiet").exists():
    report("quiet/baseline","quiet/timings")
samples=read("soak")
assert [s["i"] for s in samples]==list(range(100,1001,100))
reopened=read("restart")
assert reopened["remaining"]==0 and len(reopened["db"])==3
print("Three restarts, then local removal:",reopened)
start=samples[1]
for s in samples[1:]:
    print(s["i"],s["live"],s["blocks"],s["stored"],s["db"],s["heap"])
    assert s["undo"]==0 and s["frames"]==1 and s["uploads"]==start["uploads"]
    assert abs(s["live"]-start["live"])<=65536
    assert abs(s["blocks"]-start["blocks"])<=256
    assert abs(s["stored"]-start["stored"])<64
print("200 → 1,000 deltas:",{key:samples[-1][key]-start[key] for key in ("live","blocks","stored","db","heap","worker")})
print("Archived samples checked. Inspect trends separately.")
