"""Extend the isolated heap survey past potential browser timing-buffer limits."""
import hashlib
import json
from pathlib import Path
import sys


STEPS = (0, 20, 100, 200, 400, 600, 800, 1000, 1200, "drain")
MODES = ("idle", "mount", "cancel")
KINDS = ("long-animation-frame", "longtask")


def generate():
    source = Path(__file__).with_name("owners646.mjs").read_bytes()
    assert hashlib.sha256(source).hexdigest() == "a2f444ccfb12350c681869fed9ff06503bdd3a53a0f54cdcc99d7433858034cb"
    text = source.decode()
    # Each observer exists for a single checkpoint. Count buffered entries
    # synchronously, dropping references before the forced GC and census.
    for old, new in [
        ("['idle','reload','tools','restore','mount','cancel']", json.dumps(MODES)),
        ("[0,20,100,200]", json.dumps(STEPS)),
        ("{mode,steps:n-previous}", "{mode:n==='drain'?'idle':mode,steps:n==='drain'?60:n-previous}"),
        ("return {navigation:", """const buffered={};
          for(const type of ['long-animation-frame','longtask']){
            if(!PerformanceObserver.supportedEntryTypes.includes(type))throw Error(type);
            const obs=new PerformanceObserver(()=>{});
            obs.observe({type,buffered:true});
            buffered[type]=obs.takeRecords().length;
            obs.disconnect();
          }
          return {buffered,navigation:"""),
    ]:
        assert text.count(old) == 1
        text = text.replace(old, new)
    return text


def check(rows):
    assert [(r["mode"], r["n"]) for r in rows] == [(m, n) for m in MODES for n in STEPS]
    assert len({(r["browser"], r["state"]["adapter"], r["state"]["elements"]) for r in rows}) == 1
    print(rows[0]["browser"], rows[0]["state"]["adapter"])
    timing = ("PerformanceLongAnimationFrameTiming", "PerformanceLongTaskTiming",
              "blink::ScriptTimingInfo", "PerformanceScriptTiming", "TaskAttributionTiming")
    for mode in MODES:
        group = [r for r in rows if r["mode"] == mode]
        assert all(r["navigations"] == 1 and r["state"]["navigation"] == "navigate" for r in group)
        print(mode, *STEPS)
        for field in KINDS:
            values = [r["state"]["buffered"][field] for r in group]
            assert all(type(v) is int and v >= 0 for v in values)
            print("buffered", field, *values)
        for key in (*timing, "WebGL2RenderingContext"):
            print(key, *(r["classes"].get("native:"+key, {}).get("n", 0) for r in group))
        for name, keys in (("timing", ["native:"+k for k in timing]), ("code", ["code"])):
            print(name, "shallow bytes", *(sum(r["classes"].get(k, {}).get("bytes", 0) for k in keys)
                                           for r in group))
        print("detached", *(sum(v["n"] for k, v in r["classes"].items() if k.startswith("detached:"))
                            for r in group))
        for kind, fields in (("heap", ("usedSize", "embedderHeapUsedSize", "backingStorageSize")),
                             ("dom", ("documents", "nodes", "jsEventListeners"))):
            for key in fields:
                seq = [r["collected"][kind][key] for r in group]
                assert min(seq) > 0
                print(key, *seq, "600→1200", f"{100*(seq[-2]/seq[5]-1):+.3f}%")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3 or sys.argv[1] not in ("generate", "check"):
        sys.exit("python3 -B scripts/timing646.py generate NEW_DRIVER.mjs | check DATA.jsonl")
    if sys.argv[1] == "generate":
        with Path(sys.argv[2]).open("x") as f:
            f.write(generate())
    else:
        check(list(map(json.loads, Path(sys.argv[2]).read_bytes().splitlines())))
