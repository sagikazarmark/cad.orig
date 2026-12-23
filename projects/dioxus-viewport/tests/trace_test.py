"""Synthetic controls for the checker. These rows are never release evidence."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import os
import unittest
from unittest.mock import patch

from trace import validate


def fixture(mode, schema=5):
    rows = []
    time = 1000
    draws = [2]*3
    contexts = 3
    heap = dict(usedSize=2000000, backingStorageSize=100000, embedderHeapUsedSize=700000)

    def emit(phase, n, **fields):
        rows.append(dict(mode=mode, schema=schema, phase=phase, n=n, time=time,
                         revision="1"*40, bundle="a"*64, browser="synthetic", flags="GL",
                         gc=True, adapter="WebGL2 synthetic", dpr=1, visibility="visible",
                         size=[[320,240]]*3, draws=draws.copy(), late=0, retainedTimes=1,
                         created=contexts, uploads=contexts*9, errors=[], wasm=2097152,
                         dom=dict(documents=1, nodes=328, jsEventListeners=42), heap=heap.copy(),
                         toolsOpen=phase=="scene", elements=160, navigation="navigate",
                         timeOrigin=1000, **fields))

    emit("start",0)
    if mode=="hour":
        for i in range(240):
            phase=("moving","idle","churn","idle")[i%4]
            actions={"moving":450, "churn":60, "idle":0}[phase]
            time+=15050
            extra={}
            if phase=="moving":
                draws=[v+1 for v in draws]
                if schema==5:
                    extra=dict(afterRestore=draws.copy(),restoreHeap=heap.copy())
                draws[0]+=actions
            else:
                draws=[v+actions for v in draws]
            emit(phase,i+1,actions=actions,activeMs=15020,elapsed=time-1000,**extra)
    else:
        for phase,batches in dict(cancel=10,loss=10,mount=10,resize=10,scene=50,motion=100).items():
            time+=50
            emit(phase,0)
            step=10 if phase=="loss" else 100
            for i in range(batches):
                time+=step*35
                new=dict(cancel=3,loss=step,mount=3*step).get(phase,0)
                contexts+=new
                delta=[step,0,0] if phase in ("motion","loss") else [1 if phase=="cancel" else step]*3
                draws=[v+d for v,d in zip(draws,delta)]
                emit(phase,(i+1)*step,delta=delta,uploadDelta=new*9)
    time+=50
    emit("complete",1)
    return rows


class TraceTests(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict(os.environ,{},clear=True))
        self.enterContext(redirect_stdout(StringIO()))
        self.err=self.enterContext(redirect_stderr(StringIO()))

    def test_valid(self):
        for schema in (4,5):
            for mode in ("hour","stress"):
                validate(fixture(mode,schema))

    def test_lost_churn_submissions(self):
        for schema in (4,5):
            for view in range(3):
                for loss in (1,59):
                    rows=fixture("hour",schema)
                    missing=0
                    for row in rows:
                        if row["phase"]=="churn":
                            missing+=loss
                        row["draws"][view]-=missing
                        if "afterRestore" in row:
                            row["afterRestore"][view]-=missing
                    self.assertEqual(missing,loss*60)
                    with self.assertRaisesRegex(AssertionError,"linked submissions"):
                        validate(rows)

    def test_restore_cannot_mask_motion(self):
        rows=fixture("hour")
        rows[1]["afterRestore"][1]-=1
        with self.assertRaisesRegex(AssertionError,"restore draws"):
            validate(rows)

    def test_extra_documents_still_checks_later_batches(self):
        rows=fixture("stress")
        for row in rows:
            row["gc"]=False
        rows[0]["dom"]["documents"]=6
        with self.assertRaisesRegex(SystemExit,"extra documents"):
            validate(rows)
        rows[-2]["delta"][0]+=1
        with self.assertRaises(AssertionError):
            validate(rows)
        self.assertIn("extra documents",self.err.getvalue())

    def test_growth(self):
        for mode,start in (("hour",2),("hour",3),("stress",2)):
            rows=fixture(mode)
            for row in rows[start:]:
                row["dom"]["jsEventListeners"]+=1
            with self.assertRaisesRegex(SystemExit,"above start"):
                validate(rows)
        rows=fixture("stress")
        for i,row in enumerate(rows):
            row["heap"]["usedSize"]+=180*i
            if row["phase"]=="scene" and row["n"]>=600 or row["phase"] in ("motion","complete"):
                row["wasm"]+=65536
        with self.assertRaisesRegex(SystemExit,"scene.*capacity increased"):
            validate(rows)
        rows=fixture("hour")
        rows[3]["heap"]["usedSize"]*=3
        with self.assertRaisesRegex(SystemExit,"peak"):
            validate(rows)

    def test_cadence(self):
        rows=fixture("hour")
        for i,row in enumerate(rows[1:-1],1):
            row["time"]+=i*5000
            row["elapsed"]+=i*5000
        rows[-1]["time"]=rows[-2]["time"]+50
        with self.assertRaisesRegex(SystemExit,"activity fraction"):
            validate(rows)
        rows=fixture("stress")
        rows[2]["time"]=rows[1]["time"]+1
        with self.assertRaisesRegex(SystemExit,"batch cadence"):
            validate(rows)


if __name__=="__main__":
    unittest.main()
