"""Verify the isolated layout and context controls without opening heap snapshots."""
import json
from pathlib import Path
import sys


def layout(rows):
    indices = [0,5,20,40,60,75,100,150,200]
    assert len(rows)==4*len(indices)
    assert len({(r["browser"],r["adapter"],r["height"],r["base"]) for r in rows})==1
    sizes=rows[0]["sizes"]
    assert len(sizes)==3 and all(len(size)==2 and min(size)>1 for size in sizes)
    for trial,reserve in enumerate([False,True,True,False]):
        samples=rows[trial*len(indices):(trial+1)*len(indices)]
        for n,r in zip(indices,samples,strict=True):
            assert r["trial"]==trial and r["reserve"] is reserve and not r["errors"]
            assert r["sizes"]==sizes and r["n"]==r["hidden"]==r["restores"]==n
            assert len(r["draws"])==3 and min(r["draws"])>=n
            if reserve or n==0:
                assert 0<=r["displacement"]<=.1
            else:
                assert r["displacement"]>=r["height"]*.9>0
            assert all(type(r[k]) is int and r[k]>=0 for k in ("live","sources","buffered","bufferedSources"))
            assert r["heap"]["embedderHeapUsedSize"]>0
        for a,b in zip(samples,samples[1:]):
            assert all(b[k]>=a[k] for k in ("live","sources","buffered"))
            assert all(y-x>=b["n"]-a["n"] for x,y in zip(a["draws"],b["draws"]))
        print("layout trial",trial,"reserved",reserve,"footer displacement",samples[-1]["displacement"])
        for start,end in ((5,60),(100,200)):
            a,b=(samples[indices.index(n)] for n in (start,end))
            print(start,end,"embedder delta",b["heap"]["embedderHeapUsedSize"]-a["heap"]["embedderHeapUsedSize"],
                  "live/buffered/sources",*[f'{a[k]}→{b[k]}' for k in ("live","buffered","bufferedSources")])


def contexts(rows):
    modes=["idle","plain","mount","cancel"]
    assert [(r["mode"],r["n"]) for r in rows]==[(m,n) for m in modes for n in (0,1,2,20,40,"drain")]
    assert len({(r["browser"],r["adapter"]) for r in rows})==1
    def counts(row):
        records=row["records"]
        assert not row["errors"] and len(records)>=3
        for record in records:
            assert set(record)=={"initial","previous","detached","chain"}
            assert all(type(record[k]) is bool for k in ("initial","previous","detached"))
            chain=record["chain"]
            assert isinstance(chain,list) and (not chain or chain[-1]=="native:WebGL2RenderingContext")
        n=len(records)
        initial,previous,detached=(sum(item[k] for item in records) for k in ("initial","previous","detached"))
        assert initial<=3
        if row["n"]==0:
            assert (n,initial,previous)==(3,3,0)
        return n,initial,previous,detached
    totals=[counts(r) for r in rows]
    stable=all(t[:3]==(3,3,3) for t in totals[1:6])
    print("idle identities stable",stable)
    for r,(n,initial,previous,detached) in zip(rows,totals):
        print(r["mode"],r["n"],"contexts",n,"detached",detached,
              "initial/previous", (initial,previous) if stable else "unverified")
        if r["n"]=="drain":
            paths={tuple(item["chain"]) for item in r["records"]}
            print("drained paths",sorted(paths))


def check(read,version):
    for probe in (layout,contexts):
        name=probe.__name__
        log=f"logs/r{version}-{name}"
        assert read(log+"-runs").decode().splitlines()==["10 0",f"{version} 0"]
        for v in (10,version):
            rows=list(map(json.loads,read(f"logs/r{v}-{name}.jsonl").splitlines()))
            print(v,name,rows[0]["browser"],rows[0]["adapter"])
            probe(rows)


if __name__=="__main__":
    if not __debug__ or len(sys.argv)!=3 or not sys.argv[2].isdigit():
        sys.exit("python3 -B scripts/history646.py RUN_DIRECTORY VERSION")
    check(lambda name:(Path(sys.argv[1])/name).read_bytes(),int(sys.argv[2]))
