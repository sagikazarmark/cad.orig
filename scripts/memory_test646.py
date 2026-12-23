"""Synthetic controls for the supplementary browser memory analysis."""
from contextlib import redirect_stdout
from io import StringIO
import json
import unittest

import bundle646 as bundle
import memory646 as memory


def fixture():
    heap={k:100000 for k in memory.FIELDS}
    common=dict(errors=[],browser="synthetic",adapter="control",heap=heap)
    sample=dict(common,schema=5,mode="hour",gc=True,revision="test",bundle="fixture",restoreHeap=heap)
    phases=["start"]+["moving","idle","churn","idle"]*60+["complete"]
    hour=[dict(sample,phase=p,time=i*15000) for i,p in enumerate(phases)]
    visibility=[dict(common,mode=m,i=i) for m in ("idle","keys","canvas","gl","restore","edges")
                for i in range(61)]
    owners=[dict(common,mode=m,n=n,navigations=2 if m=="reload" else 1,
                 state=dict(adapter="control",navigation="reload" if m=="reload" else "navigate"),
                 first=dict(dom={}),collected=dict(dom={},heap=heap),
                 classes={"native:Sample":dict(n=5,bytes=100)})
            for m in ("idle","reload","tools","restore","mount","cancel") for n in (0,20,100,200)]
    kinds=("Texture","Framebuffer","Renderbuffer","Buffer","VertexArray","Sampler",
           "Sync","Query","TransformFeedback","Shader","Program")
    resources=[dict(common,mode=m,n=n,totals={k:dict(made=n+3,deleted=n,unmatched=0) for k in kinds})
               for m in ("idle","edges","resize","restore","one") for n in (0,20,60,100,200)]
    wrappers=[]
    for mode in ("canvas","targets","viewer-idle","viewer-restore"):
        for n in (0,20,60,100,200,"remount"):
            deleted=6*(5+(200 if n=="remount" else n)) if mode in ("targets","viewer-restore") else 0
            live=0 if mode=="canvas" else 3
            totals={k:dict(made=deleted+live,deleted=deleted,reachable=live,deletedReachable=0)
                    for k in kinds[:3]}
            wrappers.append(dict(common,mode=mode,n=n,initial=[[100,80],[50,40],[50,40]],totals=totals))
    return dict(hour=hour,visibility=visibility,owners=owners,resources=resources,wrappers=wrappers)


class Controls(unittest.TestCase):
    def setUp(self):
        self.data=fixture()
        self.enterContext(redirect_stdout(StringIO()))

    def analyze(self,name):
        if name=="hour":
            return memory.hour(self.data[name],["test","fixture"])
        return getattr(memory,name)(self.data[name])

    def test_flat_and_truncated(self):
        for name,rows in self.data.items():
            with self.subTest(name=name):
                self.assertFalse(self.analyze(name))
                rows.pop()
                with self.assertRaises(AssertionError):
                    self.analyze(name)

    def test_small_persistent_growth(self):
        for i,row in enumerate(self.data["hour"]):
            row["restoreHeap"]=dict(row["heap"],embedderHeapUsedSize=100000+i)
        self.assertTrue(self.analyze("hour"))

    def test_owner_count_and_detachment(self):
        for row in self.data["owners"][-4:]:
            row["classes"]["native:Sample"]["n"]+=row["n"]
        self.assertTrue(self.analyze("owners"))
        self.data=fixture()
        self.data["owners"][-1]["classes"]["detached:object:Sample"]=dict(n=1,bytes=8)
        self.assertTrue(self.analyze("owners"))

    def test_resource_balance(self):
        row=self.data["resources"][-1]["totals"]["Texture"]
        row["deleted"]-=1
        self.assertTrue(self.analyze("resources"))
        row["unmatched"]=1
        with self.assertRaises(AssertionError):
            self.analyze("resources")

    def test_deleted_wrappers(self):
        for row in self.data["wrappers"][-3:-1]:
            row["totals"]["Texture"].update(reachable=5,deletedReachable=2)
        self.assertTrue(self.analyze("wrappers"))
        self.data["wrappers"][7]["totals"]["Texture"]["made"]-=1
        with self.assertRaises(AssertionError):
            self.analyze("wrappers")

    def test_incomparable_controls(self):
        for key in ("initial","errors","adapter"):
            with self.subTest(key=key):
                self.data=fixture()
                self.data["wrappers"][-1][key]="mismatch"
                with self.assertRaises(AssertionError):
                    self.analyze("wrappers")

    def test_archive(self):
        v=bundle.RELEASE
        prefix=f"logs/r{v}-"
        files={f"timed{v}/identity":b"test fixture",prefix+"memory":b""}
        for label,names in [
            ("home-source",["home646.mjs"]),
            ("extra-sources",["restore646.mjs","recovery05.mjs","browser05.mjs","check425.sh","memory646.py"])
        ]:
            files[prefix+label]=b""
            for name in names:
                path="scripts/"+name
                files[path]=name.encode()
                files[prefix+label]+=f"{bundle.digest(files[path])} {path}\n".encode()
        files[prefix+"home-runs"]=b""
        zero="Pose { yaw: 0.0, pitch: 0.0, pan: [0.0, 0.0], zoom: 0.0 }"
        for side in (f"orig{v}",f"host{v}"):
            files[prefix+"home-runs"]+=f"{side} 0\n".encode()
            trials=[{"key":key,"from":"changed","to":zero,"frames":n}
                    for n,key in enumerate(["Home","Enter","Space"],1)]
            files[prefix+"home-"+side]=json.dumps(dict(pose=zero,triangles=111616,trials=trials)).encode()
        files[prefix+"extra-runs"]=b""
        for stage in ("wrappers","memory",f"orig{v}-recovery",f"host{v}-recovery",
                      "parent-test","parent-clippy","external"):
            files[prefix+stage]=b""
            for status in ("start",0):
                files[prefix+"extra-runs"]+=f"00 r{v}-{stage} {status}\n".encode()
        for name,rows in self.data.items():
            path=(f"timed{v}/" if name=="hour" else prefix)+name+".jsonl"
            files[path]=b"".join(json.dumps(r).encode()+b"\n" for r in rows)
            files[prefix+"memory"]+=bundle.digest(files[path]).encode()+b"\n"
        bundle.check_diagnostics(files)
        for path,old,new in [
            ("scripts/restore646.mjs",b"restore",b"wrong"),
            (prefix+"extra-runs",b"-memory 0",b"-memory 1"),
            (prefix+"visibility.jsonl",b"100000",b"100001"),
            (prefix+f"home-host{v}",b"Space",b"Home")
        ]:
            with self.subTest(path=path),self.assertRaises(AssertionError):
                bundle.check_diagnostics({**files,path:files[path].replace(old,new,1)})


if __name__=="__main__":
    if not __debug__:
        raise SystemExit("memory checks require Python assertions")
    unittest.main()
