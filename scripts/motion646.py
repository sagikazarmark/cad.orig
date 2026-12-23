"""Recompute Studio timings from raw held gestures, separately for each surface."""
import json
import math
from pathlib import Path
from statistics import median
import sys


def intervals(values):
    return [b-a for a,b in zip(values,values[1:])]


def stats(values):
    assert values and all(math.isfinite(x) and x >= 0 for x in values)
    return dict(n=len(values), median=median(values),
                p95=sorted(values)[math.ceil(.95*len(values))-1], max=max(values))


def analyze(data, summary, *, extended=False):
    assert data["pass"] and not data["errors"] and data["summary"] == summary
    assert not summary["smoke"] and len(data["gestures"]) == summary["gestures"] == 160
    assert summary["cancellations"] == ["Escape","pointercancel","lostpointercapture"]
    assert not any(summary["geometryUploads"] + summary["geometryBytes"])
    assert not summary["buildsDuringDrag"] and not summary["solidBuilds"]
    assert len(data["drift"]) == 40
    assert all(d["mm"] <= 1e-4 and d["basisError"] <= 1e-5 for d in data["drift"])
    trials = data["gestures"]
    traffic = [t for t in data["traffic"] if t["at"]>=trials[0]["pointerdown"]]
    assert traffic == [g["build"] for g in trials], "unmatched worker traffic"
    assert all(b["start"]==a["start"]+1 and a["build"]["at"]<b["pointerdown"]
               for a,b in zip(trials,trials[1:]))
    geometry = [t["geometry"] for t in trials[0]["totals"]]
    assert len(geometry)==3 and all(t["bytes"]>0 for t in geometry)
    for kind in ("translation","rotation"):
        gestures = [g for g in data["gestures"] if g["handle"].startswith(kind[0])]
        assert len(gestures) == summary[kind]["builds"] == 80
        series = {key:[] for key in ("inputMs","mainFrameMs","topFrameMs","frontFrameMs",
                                     "moveToAllViewsMs","releaseToAcceptedViewsMs")}
        for g in gestures:
            assert g["build"]["at"] >= g["pointerup"] and len(g["views"]) == 3
            assert g["build"]["kind"]=="build" and not g["build"]["held"]
            assert g["build"]["revision"]==g["start"]+1
            if extended or "accepted" in g:
                accepted=g["accepted"]
                assert len(accepted)==3 and all(f["revision"]==g["build"]["revision"]
                    and f["submitted"]>=g["build"]["at"] for f in accepted)
                assert g["commitMs"]==max(f["submitted"] for f in accepted)-g["pointerup"]
            assert [t["geometry"] for t in g["totals"]]==geometry
            assert not g["cache"]["solid_builds"] and not g["cache"]["mesh_misses"]
            times = [m["at"] for m in g["inputs"]]
            assert len(times) == 5
            assert g["pointerdown"]<=g["gotpointercapture"]<=times[0]<times[-1]<g["pointerup"]
            series["inputMs"].extend(intervals(times))
            for name, view, expected in zip(("main","top","front"),g["views"],geometry):
                assert [f["input"] for f in view]==list(range(5)), (name,"missing or duplicate input")
                assert all(f["revision"] == g["start"] for f in view)
                assert all(y["draws"]==x["draws"]+1 for x,y in zip(view,view[1:]))
                for i,(frame,end) in enumerate(zip(view,times[1:]+[g["pointerup"]])):
                    assert times[i]<=frame["submitted"]<end, (name,i,"late or premature")
                    assert frame["geometry"]==expected["bytes"], (name,i,"geometry changed")
                    assert frame["bounds"]==g["views"][0][i]["bounds"], (name,i,"linked bounds")
                series[name+"FrameMs"].extend(intervals([f["submitted"] for f in view]))
            matched = [max(view[i]["submitted"] for view in g["views"])-t for i,t in enumerate(times)]
            assert matched == g["latencies"]
            series["moveToAllViewsMs"].extend(matched)
            series["releaseToAcceptedViewsMs"].append(g["commitMs"])
        for field,values in series.items():
            measured = stats(values)
            assert measured == summary[kind][field], (kind,field)
            yield kind,field,measured


def check(root):
    held = False
    for pair in (1,2):
        baseline = {}
        for side in ("base","candidate"):
            directory = root/f"{pair}-{side}"
            data,summary = [json.loads((directory/(name+".json")).read_text())
                            for name in ("gestures","summary")]
            if side == "base":
                setup = summary["device"],summary["browser"]
            else:
                assert setup == (summary["device"],summary["browser"])
            print(pair,side,summary["browser"],summary["device"])
            for kind,key,values in analyze(data,summary,extended=(directory/"bench-source.mjs").exists()):
                issues = []
                if key.endswith("FrameMs") or key == "inputMs":
                    if values["n"] < 300 or values["p95"] > 33:
                        issues.append("count or pacing")
                if side == "base":
                    baseline[kind,key] = values
                else:
                    for metric in ("median","p95"):
                        if values[metric] > 1.10*baseline[kind,key][metric]:
                            issues.append(metric+" >10%")
                held |= bool(issues)
                print(pair,side,kind,key,values["n"],
                      *(round(values[k],3) for k in ("median","p95","max")),
                      "HOLD "+", ".join(issues) if issues else "")
    return held


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2:
        sys.exit("python3 -B scripts/motion646.py PAIRS")
    sys.exit(int(check(Path(sys.argv[1]))))
