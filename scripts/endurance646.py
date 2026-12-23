"""Disposable r27 harness variants. Keep the release sources and earlier runs unchanged."""
import hashlib
import json
from pathlib import Path
from statistics import median
import sys

from account646 import verify


REVISION = "1bd0a963286da67bb9b18b9eebfc40f5e483b0e6"
BUNDLE = "aa70fabb35be0ac4227c1c5ca4f72c30a18447b2f1617b668e7a50ccf93fb45b"
CYCLES = 100


def variant(viewer, name, sha, edits):
    source = (viewer/"tests"/(name+".mjs")).read_bytes()
    assert hashlib.sha256(source).hexdigest()==sha
    text = source.decode()
    for before, after in edits:
        assert text.count(before)==1, before
        text = text.replace(before,after)
    return text


def generate(viewer, dest):
    dest.mkdir(mode=0o700)
    browser = variant(viewer,"browser","8e25b1d95663e528b0636ce6bd05bf94169a85e6f1fb455d165def10ec7dc37d",[
        ("async function changeScale", """// Xvfb can round the scale by a few parts in 1e8.
const closeScale=(a,b)=>Math.abs(a-b)<1e-6;
async function changeScale"""),
        ("assert.deepEqual(await page.evaluate(()=>scaleEvents),[[true,false,deviceScaleFactor]]);",
         """const events=await page.evaluate(()=>scaleEvents);
  assert.equal(events.length,1);
  assert.deepEqual(events[0].slice(0,2),[true,false]);
  assert(closeScale(events[0][2],deviceScaleFactor));
  console.log('trusted resolution',deviceScaleFactor,events[0][2]);"""),
        ("initial.dpr===1.75?", "closeScale(initial.dpr,1.75)?"),
        ("assert.equal(after.dpr,deviceScaleFactor);", "assert(closeScale(after.dpr,deviceScaleFactor));"),
        ("assert.equal((await framing()).dpr,dpr);", "assert(closeScale((await framing()).dpr,dpr));"),
        ("assert.equal(await page.evaluate(()=>devicePixelRatio),dpr);",
         "assert(closeScale(await page.evaluate(()=>devicePixelRatio),dpr));"),
        ("!Number.isInteger((b.left-a.left)*devicePixelRatio)",
         "Math.abs((b.left-a.left)*devicePixelRatio-Math.round((b.left-a.left)*devicePixelRatio))>=.001"),
    ])
    qualification = variant(viewer,"qualification","a4dd0bc86065e0c2d98f53eecd89db2a3a9e5e9a904d21367946bc918d3ef8b7",[
        ("hour:3900000","hour:6600000"),
        ("for(let i=0;i<60*4;i++){", f"for(let i=0;i<{CYCLES}*4;i++){{"),
        ("if(i%4===0){\n        await page.evaluate(async ()=>{", """if(i%4===0){
        restore.layout=await page.evaluate(async reserve=>{"""),
        ("views.style.display='none';", """const footer=document.querySelector('footer');
          const height=views.getBoundingClientRect().height;
          const base=footer.getBoundingClientRect().top;
          const sizes=q.canvases().map(c=>[c.width,c.height]);
          const spacer=q.spacer??=document.createElement('div');
          spacer.style.cssText=`display:none;height:${height}px`;
          if(!spacer.isConnected)views.after(spacer);
          if(reserve)spacer.style.display='block';
          views.style.display='none';"""),
        ("views.style.display='';", """const shift=Math.abs(footer.getBoundingClientRect().top-base);
          spacer.style.display='none';
          views.style.display='';"""),
        ("await q.ready(previous);\n          await q.frame();\n        });", """await q.ready(previous);
          await q.frame();
          if(q.canvases().some((c,i)=>c.width!==sizes[i][0]||c.height!==sizes[i][1])||
             Math.abs(footer.getBoundingClientRect().top-base)>.1)throw Error('restore failed');
          const obs=new PerformanceObserver(()=>{});
          obs.observe({type:'layout-shift',buffered:true});
          const buffered=obs.takeRecords().length;
          obs.disconnect();
          return {reserve,shift,height,buffered};
        },process.env.RESERVE==='1');"""),
        ("const churnDeltas=[];", """const churnDeltas=[],cameraDeltas=[];"""),
        ("if(phase==='moving')q.canvases()", """if(phase==='moving'&&actions>1){
            cameraDeltas.push(q.draws.map((v,i)=>v-lastDraws[i]));
            lastDraws=q.draws.slice();
          }
          if(phase==='moving')q.canvases()"""),
        ("return {actions,lastActionMs,maxGapMs,churnDeltas,", """if(phase==='moving')cameraDeltas.push(q.draws.map((v,i)=>v-lastDraws[i]));
        return {actions,lastActionMs,maxGapMs,churnDeltas,cameraDeltas,"""),
    ])
    measure = (viewer/"tests/measure.mjs").read_bytes()
    assert hashlib.sha256(measure).hexdigest()=="580f80279c22800b47b925a2ed67c703dcad7051549a1ed1d641e90fd55d0d06"
    (dest/"measure.mjs").write_bytes(measure)
    (dest/"qualification.mjs").write_text(qualification)
    (dest/"browser.mjs").write_text(browser)


def audit(rows, reserve):
    assert all(r["revision"]==REVISION and r["bundle"]==BUNDLE and r["gc"] is True
               and r["schema"]==5 and r["navigation"]=="navigate" and r["visibility"]=="visible"
               and r["adapter"]==rows[0]["adapter"] and r["browser"]==rows[0]["browser"]
               and r["timeOrigin"]==rows[0]["timeOrigin"] for r in rows)
    assert len(rows)==4*CYCLES+2
    span=rows[-1]["time"]-rows[0]["time"]
    coverage=sum(min(r["activeMs"],15000) for r in rows[1:-1])/span
    assert span>=CYCLES*60000 and .95<=coverage<=1
    moving=rows[1:-1:4]
    layout=[r["layout"] for r in moving]
    assert all(l["reserve"] is reserve and l["height"]>0 and
               (0<=l["shift"]<=.1 if reserve else l["shift"]>.9*l["height"]) for l in layout)
    buffered=[l["buffered"] for l in layout]
    print("reserve",reserve,"duration ms",span,"coverage",coverage,"buffered at 1/60/75/80/100",
          *[buffered[i-1] for i in [1,60,75,80,100]])
    assert all(a<=b for a,b in zip(buffered,buffered[1:]))
    held=False
    for label,series,key in (("restore",moving,"restoreHeap"),("idle-motion",rows[2:-1:4],"heap"),
                             ("idle-churn",rows[4:-1:4],"heap")):
        for field in ("usedSize","embedderHeapUsedSize","backingStorageSize"):
            values=[r[key][field] for r in series]
            for start,end in ((0,60),(0,100),(75,100)):
                a,b=median(values[start:start+5]),median(values[end-5:end])
                increases=sum(y>x for x,y in zip(values[start:end],values[start+1:end]))
                held |= b>a*1.01 or (b>a and increases>=.8*(end-start-1))
                print(label,field,start+1,end,a,b,f"{100*(b/a-1):+.3f}%","rises",increases)
    assert all(len(r["cameraDeltas"])==r["actions"] for r in moving)
    missed=[(r["n"],i,d) for r in moving for i,d in enumerate(r["cameraDeltas"]) if d!=[1,0,0]]
    print("camera actions",sum(r["actions"] for r in moving),"unmatched intervals",len(missed),missed[:8])
    verify(rows,"hour",CYCLES)
    return held or bool(missed)


if __name__=="__main__":
    if not __debug__ or len(sys.argv)!=4 or sys.argv[1] not in ("generate","check"):
        sys.exit("python3 -B scripts/endurance646.py generate VIEWER NEW_DIRECTORY | check ORDINARY RESERVED")
    a,b=map(Path,sys.argv[2:])
    if sys.argv[1]=="generate":
        generate(a,b)
    else:
        groups=[list(map(json.loads,p.read_bytes().splitlines())) for p in (a,b)]
        assert groups[0][0]["adapter"]==groups[1][0]["adapter"]
        assert groups[0][0]["browser"]==groups[1][0]["browser"]
        failed=audit(groups[0],False)
        failed|=audit(groups[1],True)
        sys.exit(int(failed))
