"""Retain local phase observations; drop paths, display diagnostics and other actions."""
import json
from pathlib import Path
import statistics
import sys

if not __debug__:
    raise SystemExit("Require assertions")
root=Path(sys.argv[1])
report={}
for run in ("1-m45","1-m5","1-current","2-current","2-m5","2-m45"):
    source=json.loads((root/run/"rack.json").read_text())
    report[run]={k:source[k] for k in ("browser","cpu","display","started","finished")}
    for action in ("swap","coupon","coupon ZIP"):
        rows=[s for s in source["samples"] if s["action"]==action]
        assert len(rows)==20
        if action=="swap":
            assert all(s["builds"]==s["uploads"]==0 for s in rows)
        if action=="coupon":
            assert all(s["builds"]==4 and s["uploads"]==20 for s in rows)
        keys=("ms","export_worker") if action=="coupon ZIP" else ("ms","dispatch","worker","solid","mesh","builds","hits","misses","uploads")
        for key in keys:
            values=[round(s[key],3) for s in rows]
            assert min(values)>=0
            print(run,action,key,round(statistics.median(values),3),sorted(values)[18])
            report[run][action+" "+key]=values
(root/"rack.json").write_text(json.dumps(report,separators=(",",":"))+"\n")
