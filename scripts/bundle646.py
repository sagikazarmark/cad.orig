"""Private M6.46 evidence. Package a reviewed staging directory or verify a ZIP."""
import hashlib
import io
import json
import math
from pathlib import Path
import re
import stat
import sys
import tarfile
import tempfile
import tomllib
import zipfile

from orbit646 import audit as audit_orbit, compare as compare_orbit
import account646
import memory646
import history646
import rights646

RELEASE = 27
REVISION = "1bd0a963286da67bb9b18b9eebfc40f5e483b0e6"
PROJECT = "aaa7e75499ac0125dc935e4a1b60276c300f1c2e"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def valid(name):
    return (re.fullmatch(r"[a-zA-Z0-9._ +()-]+(?:/[a-zA-Z0-9._ +()-]+)*",name)
            and all(part not in (".","..") for part in name.split("/")))


def manifest(files):
    return "".join(f"{digest(blob)}  {key}\n" for key,blob in sorted(files.items())).encode()


def check_traces(files, rev, bundle, folder="timed", schema=4):
    assert files[f"{folder}/identity"].decode().split() == [rev, bundle]
    preliminary = files["README.txt"].startswith(b"PRELIMINARY:")
    names = ["smoke", "motion", "stress"]
    if not preliminary:
        names.extend(["natural", "hour"])
    stages = [f"{kind}{i}" for i in range(1,4) for kind in ("scale","occlusion")]
    stages.extend(["wgpu","reference"])
    stages.extend(item for name in names for item in (name, name+"-check"))
    runs = [line.split() for line in files[f"{folder}/runs"].decode().splitlines()]
    assert len(runs) == 2*len(stages)
    for name,start,end in zip(stages, runs[::2], runs[1::2]):
        assert start[1:] == [name,"start"] and end[1] == name and end[2].isdigit()
        assert f"{folder}/{name}.out" in files and f"{folder}/{name}.err" in files
    assert all(a[0] <= b[0] for a,b in zip(runs, runs[1:]))
    records = [line.split(maxsplit=1) for line in files[f"{folder}/traces"].decode().splitlines()]
    assert [Path(path).name for _,path in records] == [name+".jsonl" for name in names]
    for name,(sha,path) in zip(names,records):
        blob = files[folder+"/"+Path(path).name]
        assert digest(blob) == sha
        rows = list(map(json.loads,blob.splitlines()))
        assert rows[0]["phase"] == "start" and rows[-1]["phase"] == "complete"
        for r in rows:
            assert r["schema"] == schema and (r["revision"],r["bundle"]) == (rev,bundle)
            assert r["gc"] is (name!="natural")
            assert r["mode"] == ("stress" if name=="natural" else name)


def check_studio(files, extended=False):
    """Bind the host observations to their run order and checked inputs."""
    runs = [line.split() for line in files["paired/runs"].decode().splitlines()]
    names = []
    assets = {}
    for pair in range(1,7):
        for side in (("base","candidate") if pair%2 else ("candidate","base")):
            prefix = f"{pair}-{side}"
            directory = f"paired/{prefix}/"
            if extended:
                benchmark=files["scripts/subrack4.mjs"].replace(b"      mesh:e.timings.mesh,",
                    b"      input,start:e.start,received:e.received,submitted:f.submitted,encoding:e.encoding,transfer:e.transfer,decode:e.decode,packetBytes:e.bytes,upload:f.uploadMs,submit:f.submitMs,\n      mesh:e.timings.mesh,")
                assert files[directory+"bench-source.mjs"]==benchmark
            for kind in ("picks","bench"):
                names.append(f"{prefix}-{kind}")
                rows=json.loads(files[directory+kind+".json"])["samples"]
                assert len(rows)==(20 if kind=="picks" else 360)
                if extended and kind=="bench":
                    edits=[row for row in rows if row["action"] in ("width","device")]
                    assert len(edits)==40
                    for row in edits:
                        assert row["worker"]==row["received"]-row["start"]
                        assert row["ms"]==row["submitted"]-row["input"]
                        assert min(row[k] for k in ("encoding","transfer","decode","upload","submit"))>=0
                        assert row["packetBytes"]>0
            if pair<=2:
                names.append(f"{prefix}-motion")
                data=json.loads(files[directory+"gestures.json"])
                assert len(data["gestures"])==160 and data["summary"]==json.loads(files[directory+"summary.json"])
                source=files["scripts/gestures3.mjs"].replace(b"const rounds = smoke ? 3 : 30;",
                                                             b"const rounds = smoke ? 3 : 40;")
                if extended:
                    source=source.replace(b"    t.commitMs = Math.max",
                        b"    t.accepted = current.frames.map(({revision,submitted}) => ({revision,submitted}));\n    t.commitMs = Math.max")
                    for g in data["gestures"]:
                        assert len(g["accepted"])==3
                        assert g["commitMs"]==max(f["submitted"] for f in g["accepted"])-g["pointerup"]
                assert digest(source)==files[directory+"motion-source"].decode().strip()
            body=files[directory+"assets"]
            assert assets.setdefault(side,body)==body
            paths=[line.split(maxsplit=1)[1] for line in body.decode().splitlines()]
            assert paths and [p+": OK" for p in paths]==files[directory+"verified"].decode().splitlines()
    assert assets["base"]!=assets["candidate"]
    for mode in ("preview","assembly"):
        names.append(mode)
        data=json.loads(files[f"paired/{mode}.json"])
        assert data["mode"]==mode and [r["cycle"] for r in data["checkpoints"]]==list(range(0,1501,100))
    assert len(runs)==2*len(names) and all(a[0]<=b[0] for a,b in zip(runs,runs[1:]))
    for name,start,end in zip(names,runs[::2],runs[1::2]):
        assert start[1:]==[name,"start"] and end[1]==name and end[2].isdigit()
        assert all(f"paired/{name}.{ext}" in files for ext in ("out","err"))
    paths=[line.split(maxsplit=1)[1] for line in files["paired/control-assets"].decode().splitlines()]
    assert paths and [p+": OK" for p in paths]==files["paired/control-verified"].decode().splitlines()


def check_packages(files, sources, version, prefix):
    shipped={"dioxus-viewport"+suffix for suffix in ("","-core","-wgpu")}
    archives={n:f"{prefix}packages/{n}-0.1.0.crate" for n in shipped}
    checksums={n:digest(files[path]) for n,path in archives.items()}
    logs=f"logs/r{version}-"
    assert files[logs+"dry"].count(b"aborting upload due to dry run")==3
    for name,path in archives.items():
        sha=checksums[name]
        assert sha.encode() in files[logs+"package"]
        record=json.loads(files[f"{prefix}index/{name}"])
        assert (record["name"],record["vers"],record["cksum"])==(name,"0.1.0",sha)
        if version>=14:
            assert f"Staged: {Path(path).name} {sha}".encode() in files[logs+"install"]
            original=files["packages/"+Path(path).name]
            assert (original!=files[path])==(name=="dioxus-viewport")
            if version==RELEASE:
                previous=files["release14/packages/"+Path(path).name]
                assert (previous!=files[path])==(name=="dioxus-viewport")
        with tarfile.open(fileobj=io.BytesIO(files[path])) as tar:
            members=tar.getmembers()
            assert len({m.name for m in members})==len(members)
            crate=f"crates/{name}/"
            expected={p.removeprefix(crate) for p in sources if p.startswith(crate)}
            expected.update({"Cargo.toml.orig","Cargo.lock"})
            assert {m.name.split("/",1)[1] for m in members}==expected
            for entry in members:
                root,leaf=entry.name.split("/",1)
                assert root==name+"-0.1.0" and entry.isfile() and valid(leaf)
                blob=tar.extractfile(entry).read()
                if leaf in ("Cargo.toml","Cargo.toml.orig","Cargo.lock"):
                    assert files[prefix+"manifests/"+entry.name]==blob
                if leaf=="Cargo.toml":
                    package=tomllib.loads(blob.decode())["package"]
                    assert package["name"]==name and package["rust-version"]=="1.97"
                elif leaf=="Cargo.lock":
                    siblings=[p for p in tomllib.loads(blob.decode())["package"] if p["name"] in shipped-{name}]
                    required={d["name"] for d in record["deps"] if d["name"] in shipped}
                    assert {p["name"] for p in siblings}==required and len(siblings)==len(required)
                    for pkg in siblings:
                        assert pkg["source"].startswith("registry+") and pkg["checksum"]==checksums[pkg["name"]]
                else:
                    assert sources[crate+leaf.removesuffix(".orig")]==digest(blob)
    for client in ("triangle","linked"):
        lock=tomllib.loads(files[logs+client+".lock"].decode())
        resolved=[p for p in lock["package"] if p["name"] in shipped]
        assert len(resolved)==3 and {p["name"] for p in resolved}==shipped
        for pkg in resolved:
            assert pkg["source"].startswith("registry+") and pkg["checksum"]==checksums[pkg["name"]]
        if version>=14:
            old=tomllib.loads(files[f"logs/r6-{client}.lock"].decode())
            for pkg in old["package"]:
                if pkg["name"]=="dioxus-viewport":
                    pkg["checksum"]=checksums[pkg["name"]]
            assert lock==old
    if version>=14:
        install=files[logs+"install"]
        linked=b"demo wgpu WebGL2 reload and local-only checks passed"
        for marker in (b"Interrupted after renderer: facade resolution rejected",
                        b"triangle WebGL2 reload and local-only checks passed",
                        b"release: 1.100.1",b"/linked/viewer_bg.wasm",b"/triangle/viewer_bg.wasm"):
            assert marker in install, (version,marker)
        assert sources["demo/src/main.rs"].encode() in install
        if version==14:
            # The original CDP scale override delivered no resolution event.
            # Require both that failure and the same installed viewer's replay.
            assert linked not in install and b"browser.mjs:326:20" in install and b"TimeoutError" in install
            assert b"r14-install 1" in files[logs+"runs"]
            replay=files[logs+"replay-install"]
            assert linked in replay and b"install 1 0" in files[logs+"replay-runs"].splitlines()
            wasm,=re.findall(rb"^([a-f0-9]{64})  .*?/linked/viewer_bg\.wasm$",install,re.M)
            assert re.findall(rb"^([a-f0-9]{64})  .*?/linked/viewer_bg\.wasm$",replay,re.M)==[wasm]
            assert digest(files[logs+"replay.mjs"])=="87f218192406c5eebf7498676fd250827cf57374e5ea7c0b81e7405fdc7e9ec8"
            for name,key in [("14.mjs",logs+"replay.mjs"),("measure.mjs","followup26/tests/measure.mjs"),
                             ("qualification.mjs","followup26/tests/qualification.mjs")]:
                assert f"{digest(files[key])}  {name}".encode() in replay.splitlines()
            assert b"AssertionError [ERR_ASSERTION]: Legacy" in files[logs+"replay-fractional"]
            assert files[logs+"before-left.png"]!=files[logs+"before-right.png"]
            assert files[logs+"before-left.png"]==files[logs+"aligned-right.png"]
            assert files[logs+"final-replay-runs"].splitlines()==[b"1.75 0",b"2 0"]
            assert all(linked in files[logs+"final-replay-"+scale] for scale in ("1.75","2"))
        else:
            assert linked in install
    return set(archives.values())


def check_updated_traces(files, version, revision):
    folder=f"timed{version}"
    assert f"logs/r{version}-source.tsv" in files
    smoke=list(map(json.loads,files[f"logs/r{version}-smoke.jsonl"].splitlines()))
    bundle=smoke[0]["bundle"]
    assert smoke[-1]["phase"]=="complete"
    assert all((r["revision"],r["bundle"],r["schema"],r["mode"],r["navigation"])==
               (revision,bundle,5,"smoke","navigate") for r in smoke)
    check_traces(files,revision,bundle,folder,5)
    compare_orbit(files.__getitem__,version)
    assets=files[folder+"/assets"].splitlines()
    assert len(assets)==12 and assets[:3]==files[f"logs/r{version}-assets"].splitlines()
    for line in assets[-4:]:
        sha,name=line.decode().split()
        assert digest(files[f"followup{version}/"+name])==sha
    for line in files[f"logs/r{version}-collectors"].decode().splitlines():
        sha,path=line.split()
        assert digest(files["scripts/"+Path(path).name])==sha
    for key in ("smoke","motion","stress","natural","hour"):
        assert all(json.loads(line)["navigation"]=="navigate"
                   for line in files[f"{folder}/{key}.jsonl"].splitlines())
    reload_rows=list(map(json.loads,files[f"logs/r{version}-reload.jsonl"].splitlines()))
    assert len(reload_rows)==198 and reload_rows[-1]["phase"]=="complete"
    assert all((r["revision"],r["bundle"],r["schema"],r["mode"],r["navigation"])==
               (revision,bundle,5,"stress","reload") and r["gc"] is False for r in reload_rows)


def check_callbacks(files, version):
    """Check both linked poses and intentional miscounts, including the failing step."""
    prefix=f"logs/r{version}-"
    records=[line.split() for line in files[prefix+"runs"].decode().splitlines()]
    def receipt(stage, expected):
        rows=[row for row in records if row[1]==f"r{version}-{stage}"]
        assert [row[2] for row in rows]==["start",str(expected)] and rows[0][0]<=rows[1][0]
        return files[prefix+stage]
    for mode,view in [("duplicate",0),("missing",1)]:
        body=receipt("inject-"+mode,1)
        assert f"producer saw wrong step 6, leader 0, view {view}:".encode() in body
    log=receipt("reentry",0)
    def data(label):
        value,=[line.removeprefix(label) for line in log.splitlines() if line.startswith(label)]
        return json.loads(value)
    orders=data(b"linked Frame.pose and drain ")
    assert len(orders)==2
    for leader,order in enumerate(orders):
        assert order["firstReport"]==dict(view=leader,draws=[1,1])
        assert order["draws"]==[12,12] and order["unit"]==[1,1]
        left,right=order["seq"]
        assert left==right and len(left)==12
        for i,pose in enumerate(left,1):
            assert abs(pose[0]-(.3053982-.16*i))<1e-5
            assert pose[1:]==[-.23452032,0,0,0]
    for marker,n in [(b"zoom limit round trip ",4),(b"linked rotation round trip ",4),
                     (b"pan gain ",2),(b"collapsed capture ",2),(b"nested blur ",6),
                     (b"failed sibling ",4)]:
        assert sum(line.startswith(marker) for line in log.splitlines())==n
    if version==26:
        for name,marker in {
            "old-reentry":b"RuntimeError: unreachable",
            "nested-frames":b'reports preceded linked submission or leader {"view":0,"draws":[1,0]}',
            "nested-begin":b"RuntimeError: unreachable","nested-move":b"RuntimeError: unreachable",
            "nested-restart":b"RuntimeError: unreachable","nested-failure":b"actual: '1'",
            "stale-dimension":b"actual: [ 'edit', 'error', 'edit' ]",
            "stale-identity":b"actual: [ 18 ]","stale-markers":b"actual: 2,",
            "stale-pinch":b"actual: [ 0.3053982, -0.23452032 ]",
            "stale-resize":b"pinch after resize:", "stale-clamp":b"zoom limit round trip: 2.8 -> 2.306",
            "stale-gain":b"expected 20 px, got 40.", "stale-collapse":b"collapse retained capture: width",
            "stale-rotation":b"linked rotation round trip: 2.8 -> 2.306",
        }.items():
            assert marker in receipt(name,1),name
        assert b"synchronous blur retained hover" in files[prefix+"before-blur-hover"]
        return
    assert REVISION.encode() in log.splitlines()
    assert data(b"blur cleared hover ")==dict(captured=False,events=[
        "host-hover-0-true","host-begin",True,"host-cancel","host-hover-0-false"])
    owner=data(b"last owner cancelled ")
    assert owner["retired"]==dict(ids=[1000001],cancelled=[1000001],reports=[],views=0)
    assert owner["fresh"]["batches"]==1
    a,b=sorted(s.split() for s in owner["fresh"]["reports"])
    assert (a[0],b[0])==("0","1") and a[1:]==b[1:] and len(a)==6


def check_inventory(files):
    original=json.loads(files["notices/inventory.json"])
    locked=json.loads(files["logs/r27-inventory.json"])
    fresh=json.loads(files["logs/r27-fresh-inventory.json"])
    assert original==locked and len(locked)==392 and len(fresh)==393
    for records in (locked,fresh):
        assert sum(not row["texts"] for row in records)==54
        texts={sha for row in records for sha in row["texts"].values()}
        assert len(texts)==233 and all(digest(files["notices/"+sha])==sha for sha in texts)
    def packages(data):
        return {(row["name"],row["version"]) for row in tomllib.loads(data.decode())["package"]}
    for old,new in (("Cargo.lock","fresh27"),("demo/Cargo.lock","demo")):
        before=packages(files["project/"+old])
        after=packages(files[f"logs/r27-fresh-{new}.lock"])
        assert before-after=={("tokio","1.54.2"),("toml_edit","0.25.21+spec-1.1.0")}
        assert after-before=={("tokio","1.55.0"),("toml_edit","0.25.22+spec-1.1.0"),
                              ("windows-link","0.101.0")}


def check_display(files):
    """Recompute the constrained fixture and preserve the original headed failure."""
    prefix=f"logs/r{RELEASE}-"
    for probe in ("layout","contexts","density"):
        hashes={path:sha for sha,path in (line.split() for line in
                files[prefix+probe+"-source"].decode().splitlines())}
        assert set(hashes)=={"scripts/browser05.mjs",f"scripts/{probe}646.mjs"}
        assert all(digest(files[path])==sha for path,sha in hashes.items())
    assert [row.split()[1:] for row in files[prefix+"serial"].decode().splitlines()[:2]]==[
        ["density","start"],["density","0"]]
    rows=list(map(json.loads,files[prefix+"density"].splitlines()))
    assert len({(r["browser"],r["adapter"],tuple(r["css"])) for r in rows})==1
    settings=[("High",1.25,4),("Fast",.65,1),("Scale only",1.25,1),("AA only",1,4),("High",1.25,4)]
    expected=[(dpr,*setting) for dpr in (2.25,3) for setting in settings]
    for r,(dpr,preset,scale,samples) in zip(rows,expected,strict=True):
        assert (r["preset"],r["samples"],r["dpr"])==(preset,samples,dpr)
        assert r["label"].startswith(f"Comparison: {preset}.")
        requested=[math.floor(x*dpr*scale+.5) for x in r["css"]]
        assert len(requested)==2 and 0<min(requested)<=max(requested)<=4096
        bpp=36 if samples==4 else 8
        limit=min(6_000_000 if samples==4 else 4_000_000,80*1024**2//bpp)
        factor=min(1,math.sqrt(limit/math.prod(requested)))
        pixels=[math.floor(x*factor) for x in requested]
        if preset=="High":
            assert factor<1
        assert requested==r["requested"] and pixels==r["expected"]==r["pixels"]
        assert math.prod(pixels)*bpp==r["bytes"]<=80*1024**2
        assert f'{pixels[0]}×{pixels[1]} · {samples}× AA · {r["bytes"]/1024**2:.1f} MiB' in r["report"]
    codes={name:status for _,name,status in (line.split() for line in
           files[prefix+"runs"].decode().splitlines())}
    for stage,backend in (("headed","wgpu"),("headed-reference","three-d")):
        body=files[prefix+stage].decode()
        data,=[json.loads(line) for line in body.splitlines() if line.startswith('{"backend"')]
        assert data["backend"]==backend and data["headed"] is True
        assert data["visible"] is True and data["focused"] is True
        assert data["losses"]==[] and data["uploadDelta"]==0 and abs(1-data["dpr"])<1e-6
        assert data["adapter"]==rows[0]["adapter"] and "headed Chromium "+rows[0]["browser"] in body
        held,demand=audit_orbit(data)
        assert not held
        complete=f"demo {backend} WebGL2 reload and local-only checks passed"
        if stage=="headed":
            assert codes[f"r{RELEASE}-{stage}"]=="1" and complete not in body
            assert "at changeScale" in body and "1.750000037252903" in body and "false, 1.75 ]" in body
        else:
            assert codes[f"r{RELEASE}-{stage}"]=="0" and complete in body
        print(stage,"intervals",data["activeIntervals"],"p95",data["activeP95"],
              "demand",dict(demand),"tour exit",codes[f"r{RELEASE}-{stage}"])


def check_diagnostics(files):
    """Keep control results separate from the decision to release."""
    prefix=f"logs/r{RELEASE}-"
    for label, names in [
        ("home-source", {"home646.mjs"}),
        ("extra-sources", {"restore646.mjs","recovery05.mjs","browser05.mjs","check425.sh","memory646.py"}),
    ]:
        rows=[line.split() for line in files[prefix+label].decode().splitlines()]
        assert len(rows)==len(names) and {path for _,path in rows}=={"scripts/"+name for name in names}
        assert all(digest(files[path])==sha for sha,path in rows)
    home=[line.split() for line in files[prefix+"home-runs"].decode().splitlines()]
    assert [side for side,_ in home]==[f"orig{RELEASE}",f"host{RELEASE}"]
    zero="Pose { yaw: 0.0, pitch: 0.0, pan: [0.0, 0.0], zoom: 0.0 }"
    for side,status in home:
        body=files[prefix+"home-"+side]
        assert status.isdigit()
        if status!="0":
            print("HOLD",side,"keyboard test exit",status)
            continue
        data=json.loads(body)
        assert data["triangles"]==111616 and data["pose"]==zero
        trials=data["trials"]
        assert [t["key"] for t in trials]==["Home","Enter","Space"]
        assert all(t["from"]!=zero and t["to"]==zero for t in trials)
        assert 0<trials[0]["frames"]<trials[1]["frames"]<trials[2]["frames"]
    receipts=[row.split() for row in files[prefix+"extra-runs"].decode().splitlines()]
    assert len(receipts)%2==0 and all(a[0]<=b[0] for a,b in zip(receipts,receipts[1:]))
    statuses={}
    for begin,end in zip(receipts[::2],receipts[1::2]):
        assert begin[2]=="start" and begin[1]==end[1] and end[2].isdigit()
        assert begin[1] not in statuses and "logs/"+begin[1] in files
        statuses[begin[1]]=int(end[2])
    assert {f"r{RELEASE}-{stage}" for stage in (
        "wrappers","memory",f"orig{RELEASE}-recovery",f"host{RELEASE}-recovery",
        "parent-test","parent-clippy","external")}==statuses.keys()
    # Recompute from the archived JSONL using local code only. A complete
    # diagnostic with a retention alert remains valid negative evidence.
    timed=f"timed{RELEASE}/"
    def rows(path):
        blob=files[path]
        assert digest(blob).encode() in files[prefix+"memory"],path
        return list(map(json.loads,blob.splitlines()))
    held=memory646.hour(rows(timed+"hour.jsonl"),files[timed+"identity"].decode().split())
    for check in (memory646.visibility,memory646.owners,memory646.resources,memory646.wrappers):
        held |= check(rows(prefix+check.__name__+".jsonl"))
    assert statuses[f"r{RELEASE}-memory"]==int(held)
    assert (b"HOLD for memory review" in files[prefix+"memory"])==held


def check(files):
    rev,tree=files["SOURCE.txt"].decode().split()
    assert all(re.fullmatch("[a-f0-9]{40}",s) for s in (rev,tree))
    for name in ("README.txt","docs/m6.46/decision.md","docs/m6.46/ledger.md",
                 "logs/r6-source.tsv","logs/r6-package","logs/r6-dry",
                 "logs/r6-97","logs/r6-check","logs/r6-parity","logs/r6-smoke.jsonl",
                 "logs/r6-sizes.tsv","scripts/sequence646.sh","tests/trace.py"):
        assert files[name],name
    smoke=list(map(json.loads,files["logs/r6-smoke.jsonl"].splitlines()))
    assert smoke[-1]["phase"]=="complete" and all(r["revision"]==rev and r["schema"]==4 for r in smoke)
    for row in json.loads(files["notices/inventory.json"]):
        for value in row["texts"].values():
            assert digest(files["notices/"+value])==value
    sources={path:sha for sha,path in (line.split("\t") for line in
             files["logs/r6-source.tsv"].decode().splitlines())}
    archives=check_packages(files,sources,6,"")
    for path in ("tests/trace.py","tests/browser.mjs","tests/qualification.mjs","tests/measure.mjs"):
        assert digest(files[path])==sources[path]
    if "logs/r7-source.tsv" in files:
        followup = {path:sha for sha,path in (line.split("\t") for line in
                    files["logs/r7-source.tsv"].decode().splitlines())}
        assert sources.keys() == followup.keys()
        changes = {path for path in sources if sources[path]!=followup[path]}
        assert changes == {"demo/src/main.rs","tests/browser.mjs"}
        for path in changes:
            assert digest(files["project/"+path]) == sources[path]
            assert digest(files["followup/"+path]) == followup[path]
    scheduler="crates/dioxus-viewport/src/web/schedule.rs"
    for version in range(8,RELEASE+1):
        source = f"logs/r{version}-source.tsv"
        if source not in files:
            continue
        updated = {path:sha for sha,path in (line.split("\t") for line in
                   files[source].decode().splitlines())}
        added={"tests/trace_test.py"}
        if version>=17:
            added.add(scheduler)
        assert updated.keys() == sources.keys() | added
        changes = {path for path in updated if updated[path]!=sources.get(path)}
        expected = {"demo/src/main.rs","tests/browser.mjs","tests/trace.py",
                    "tests/trace_test.py","tests/qualification.mjs","tests/measure.mjs",
                    "justfile","COMPARISON.md","RELEASE.md"}
        if version>=9:
            expected.add("demo/src/style.css")
        if version>=10:
            expected.update({"tests/packages.py","tests/registry.py"})
        if version>=13:
            expected.update({"README.md","crates/dioxus-viewport/src/web.rs"})
        if version>=17:
            expected.add(scheduler)
        if version>=20:
            expected.add("crates/dioxus-viewport/src/web/overlay.rs")
        if version>=21:
            expected.add("demo/src/compare.rs")
        if version>=23:
            expected.add("crates/dioxus-viewport/src/controls.rs")
        assert changes == expected
        for path in changes:
            assert digest(files[f"followup{version}/"+path]) == updated[path]
        if version==10:
            measured = updated
        if version==11:
            assert "logs/r10-source.tsv" in files
            assert {path for path in updated if measured[path]!=updated[path]} == {
                "RELEASE.md","tests/trace.py","tests/trace_test.py","tests/packages.py","tests/registry.py"}
        if version==14:
            assert digest(files[source])=="668e2ed38800e2db1e9cdaf2d4e9277c0386149b3cf24d3aef059e5bf2e78287"
            assert files["release14/SOURCE.txt"].decode().split()==[
                "ab961aa2980ff43f1c66e787a19e94d28c05044b","b604c82e2c2862961f68cb628d6199a5b7efddab"]
            archives.update(check_packages(files,updated,14,"release14/"))
            captured=updated
        if version==15:
            assert "logs/r14-source.tsv" in files
            assert digest(files[source])=="e84a409c1b55a36c7da8841cb3529a9caf46a742e84532443478e1bfe31fa015"
            assert {p for p in updated if updated[p]!=captured[p]}=={"tests/trace.py","tests/trace_test.py"}
            checked=updated
        if version==16:
            assert digest(files[source])=="3e20bf58864baab7f16b3d54386727c602a3acd040ecd584fe7d4e42a7c5ba00"
            assert {p for p in updated if updated[p]!=checked[p]}=={
                "crates/dioxus-viewport/src/web.rs","tests/browser.mjs"}
            split=updated
        if version==17:
            assert digest(files[source])=="a9ea4425aeef19b1f5cfad762b02d8103a596b4c88d84b5c0c55620870831d0e"
            assert {p for p in updated if updated[p]!=split.get(p)}=={
                scheduler,"crates/dioxus-viewport/src/web.rs","tests/browser.mjs",
                "tests/measure.mjs","COMPARISON.md"}
            grouped=updated
        if version==18:
            assert digest(files[source])=="78601fe7c798ab4db4b43d24eb3df3a72e8e2ec910e7196eb924206fc9514e96"
            assert {p for p in updated if updated[p]!=grouped[p]}=={
                scheduler,"crates/dioxus-viewport/src/web.rs","tests/browser.mjs"}
            nested=updated
        if version==19:
            assert digest(files[source])=="ade77ce3831a3d2ca46fcca3f088fade888b7e7a405ffcbc144a8a20bfc69659"
            assert {p for p in updated if updated[p]!=nested[p]}=={
                "README.md","crates/dioxus-viewport/src/web.rs"}
            guarded=updated
        if version==20:
            assert digest(files[source])=="e87356aa60731c8a67e8ed1f8c1a021e227fe4364dcdf74efdcd4c2a0d071bd6"
            assert {p for p in updated if updated[p]!=guarded[p]}=={
                "crates/dioxus-viewport/src/web/overlay.rs","crates/dioxus-viewport/src/web.rs"}
            edits=updated
        if version==21:
            assert digest(files[source])=="2c67464ea4c497d3eb12d6d25e47e1933253b94c5bc04f15d0cdba697fbcd748"
            assert {p for p in updated if updated[p]!=edits[p]}=={
                "crates/dioxus-viewport/src/web/overlay.rs","crates/dioxus-viewport/src/web.rs",
                "demo/src/compare.rs","README.md","tests/browser.mjs"}
            pinch=updated
        if version==22:
            assert digest(files[source])=="5272c7f1f0daf46ac5b2ad017be2b8e900fb0a6331fa59126665676def16d9a1"
            assert {p for p in updated if updated[p]!=pinch[p]}=={"crates/dioxus-viewport/src/web.rs"}
            resized=updated
        if version==23:
            assert digest(files[source])=="9e43e826ec2cab82c83b96a75f5abab39ef26362ea511de2cc3ef2b33fbb03a6"
            assert {p for p in updated if updated[p]!=resized[p]}=={
                "crates/dioxus-viewport/src/web.rs","crates/dioxus-viewport/src/controls.rs"}
            limits=updated
        if version==24:
            assert digest(files[source])=="5a89ebbde93bcf2743d497a8e922bad39c08c2526d4a8ebcfc14702bd9d79c00"
            assert {p for p in updated if updated[p]!=limits[p]}=={"crates/dioxus-viewport/src/controls.rs"}
        if version==25:
            assert files[source]==files["logs/r24-source.tsv"]
            failed_build=updated
            def parent_sources(v):
                return {name:sha for sha,name in (row.split() for row in
                    files[f"logs/r{v}-verified-sources"].decode().splitlines())}
            old,new=map(parent_sources,(24,25))
            assert old.keys()==new.keys() and len(new)==10
            assert {k for k in old if old[k]!=new[k]}=={"scripts/test05.mjs","crates/lab/src/main.rs"}
            for name,sha in new.items():
                if name.startswith("scripts/"):
                    retained={"scripts/reentry646.mjs":"logs/r26-reentry-driver.mjs",
                              "scripts/reentry646.rs":"logs/r26-reentry-host.rs"}
                    assert digest(files[retained.get(name,name)])==sha
        if version==26:
            assert digest(files[source])=="bb575591cce531d9f4cfc9ee6bcad8d30fff62d985e5d0a609eed6d1312923b5"
            assert {p for p in updated if updated[p]!=failed_build[p]}=={scheduler,"tests/browser.mjs"}
            assert files["logs/r26-verified-sources"]==files["logs/r25-verified-sources"]
            for stage in ("check","build","reentry"):
                assert b"error[E0503]" in files["logs/r25-"+stage]
            check_callbacks(files,version)
            corrected=updated
        if version==27:
            check_inventory(files)
            serial = account646.receipt(files.__getitem__)
            assert serial == files["release27/serial.sha256"]
            assert digest(serial)=="2e467d2d0df8f9d185a0566211297346ca7327c000a80dd0ba8dd782445de0aa"
            account646.check(files.__getitem__)
            assert digest(files["logs/r27-rights.json"])=="ddf9fe95dc7de27f2c44b24b2097478697afaaeecd0298e47ea7c701b4e7c0b0"
            rights646.audit(files.__getitem__)
            assert digest(files[source])=="a8f47df63a3bc0f502745846bf4cecdd65b1ac211e01f7ee45d781dbea2ce04e"
            assert {p for p in updated if updated[p]!=corrected[p]}=={
                "crates/dioxus-viewport/src/web.rs","demo/src/compare.rs","tests/browser.mjs"}
            current=parent_sources(version)
            assert current.keys()==new.keys() and {p for p in new if current[p]!=new[p]}=={
                "scripts/reentry646.mjs","scripts/reentry646.rs"}
            for name,sha in current.items():
                if name.startswith("scripts/"):
                    assert digest(files[name])==sha
            check_callbacks(files,version)
        if version==RELEASE:
            prefix=f"release{version}/"
            assert files[prefix+"SOURCE.txt"].decode().split()==[REVISION,PROJECT]
            archives.update(check_packages(files,updated,version,prefix))
            assert f"timed{version}/identity" in files and f"paired{version}/runs" in files
            check_diagnostics(files)
            check_display(files)
            history646.check(files.__getitem__,version)
    for version in (7,10,11):
        for client in ("linked","triangle"):
            lock=f"logs/r{version}-{client}.lock"
            if lock in files:
                assert files[lock]==files[f"logs/r6-{client}.lock"]
    assert archives=={s for s in files if s.endswith(".crate")}
    for name,blob in files.items():
        assert valid(name) and not name.endswith((".wasm",".exe",".so",".pem",".key"))
        if name.startswith("notices/") or name.endswith((".crate",".png",".ppm")) or blob.startswith(b"P6\n"):
            continue
        if re.fullmatch(r"followup(?:1[0-9]|2[0-7])/tests/packages\.py",name):
            # The source itself checks this exact denylist of path prefixes.
            prefixes = b'("/' + b'home/", "/' + b'Users/", "/tmp/", "file://")'
            blob=blob.replace(prefixes,b'',1)
        assert not re.search(rb"/(?:home|Users|dev/shm|nix/store)/|ghp_[A-Za-z0-9]{20}|github_pat_[A-Za-z0-9]{20}",blob),name
        if name.endswith(".json"):
            json.loads(blob)
    if "timed/identity" in files:
        check_traces(files, rev, smoke[0]["bundle"])
    if "paired/runs" in files:
        check_studio(files)
    paired=f"paired{RELEASE}/"
    if paired+"runs" in files:
        assert files[f"logs/r{RELEASE}-host-source"].splitlines()[0]==REVISION.encode()
        check_studio({name.replace(paired,"paired/",1):blob for name,blob in files.items()
                      if name.startswith((paired,"scripts/"))},extended=True)
    if "timed10/identity" in files:
        check_updated_traces(files,10,"b0baae7937c722e91625839884aa8311f0ce238d")
    if f"timed{RELEASE}/identity" in files:
        check_updated_traces(files,RELEASE,REVISION)
    print("Verified package bytes, staged checksums, consumer locks and notice texts")


def pack(root,out):
    files={}
    for path in root.rglob("*"):
        assert not path.is_symlink() and path.resolve().is_relative_to(root.resolve())
        if path.is_file():
            files[path.relative_to(root).as_posix()]=path.read_bytes()
    check(files)
    assert "SHA256SUMS" not in files
    files["SHA256SUMS"]=manifest(files)
    with zipfile.ZipFile(out,"x") as archive:
        for name,blob in sorted(files.items()):
            info=zipfile.ZipInfo(name,(1980,1,1,0,0,0))
            info.external_attr=0o100644<<16
            archive.writestr(info,blob,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)


def verify(path):
    with tempfile.TemporaryDirectory() as temp, zipfile.ZipFile(path) as archive:
        names=archive.namelist()
        assert names==sorted(set(names)) and all(map(valid,names))
        assert sum(i.file_size for i in archive.infolist())<128*1024**2
        assert all(stat.S_ISREG(i.external_attr>>16) for i in archive.infolist())
        assert archive.testzip() is None
        archive.extractall(temp)
        files={name:(Path(temp)/name).read_bytes() for name in names}
        assert files.pop("SHA256SUMS")==manifest(files)
        check(files)
        print(len(names),"files",path.stat().st_size,"bytes",digest(path.read_bytes()))


if __name__=="__main__":
    if not __debug__ or len(sys.argv) not in (2,3):
        sys.exit("python3 -B scripts/bundle646.py [reviewed-stage] archive.zip")
    if len(sys.argv)==3:
        pack(Path(sys.argv[1]),Path(sys.argv[2]))
    verify(Path(sys.argv[-1]))
