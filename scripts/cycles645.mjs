// Retention fixture only. Browser DOM events, release allocator counter build.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const [out,mode,fixture]=process.argv.slice(2);
const server=await serve(process.env.DIST);
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const p=await browser.newPage({viewport:{width:1080,height:720}});
const cdp=await p.context().newCDPSession(p);
const errors=[];
p.on('pageerror',e=>errors.push(String(e)));
p.on('dialog',d=>d.accept(d.defaultValue()));
await p.addInitScript(()=>{
  Object.defineProperty(navigator,'gpu',{value:undefined});
  window.live=window.created=window.jobs=window.inFlight=window.displays=window.displayBytes=0;
  window.Worker=class extends Worker{
    constructor(...args){
      super(...args);live++;created++;
      this.addEventListener('message',e=>{
        if(this.display){
          inFlight--;
          if(e.data.meta)displayBytes=JSON.parse(e.data.meta).capacity;
        }
      });
    }
    postMessage(d,...args){
      if(d.kind==='build')jobs++;
      if(d.kind==='display-v1'){displays++;this.display=true;inFlight++;}
      if(this.display&&d.kind==='export')throw Error('display export');
      super.postMessage(d,...args);
    }
    terminate(){if(!this.dead)live--;this.dead=true;super.terminate();}
  };
});
const report={mode,errors,checkpoints:[],version:browser.version()};
const settledHeap=process.env.SETTLED_HEAP==='1';
async function collect(){
  await cdp.send('HeapProfiler.collectGarbage');
  return {...await cdp.send('Runtime.getHeapUsage'),...await cdp.send('Memory.getDOMCounters')};
}
await p.exposeFunction('record',async row=>{
  const checkpoint={...row,...await collect()};
  // Keep the original reading. Measure again after the browser can process
  // deferred cleanup, with the workload still paused at the same revision.
  if(settledHeap){
    await p.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done()))));
    checkpoint.settled=await collect();
  }
  report.checkpoints.push(checkpoint);
  fs.writeFileSync(out,JSON.stringify(report,null,2));
});
try{
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
  if(fixture)await p.locator('#import').setInputFiles(fixture);
  const assembly=mode==='assembly';
  if(assembly)await p.locator('#edit-component:enabled').waitFor();
  else {await p.click('#row-size');await p.click('.inspection-display summary');await p.check('#preview-draft');}
  if(settledHeap){
    await p.waitForFunction(()=>document.querySelector('.adapter')?.textContent.startsWith('WebGL2'));
    report.adapter=await p.locator('.adapter').first().textContent();
  }
  await p.evaluate(async ({assembly,n})=>{
    const api=await import('./cad-studio.js');
    const el=s=>document.querySelector(s), raf=()=>new Promise(r=>requestAnimationFrame(r));
    const engine=()=>JSON.parse(el('main').dataset.engine);
    const frame=()=>JSON.parse(el('[data-frame]')?.dataset.frame||'{}');
    const wait=async (fn,label)=>{
      const start=performance.now();
      while(!fn()){if(performance.now()-start>15000)throw Error(label+' '+document.body.innerText.slice(-700));await raf();}
    };
    const click=async selector=>{
      await wait(()=>el(selector)&&!el(selector).disabled,selector);
      el(selector).click();await raf();
    };
    const fill=async (s,value)=>{
      const field=el(s);field.value=value;field.dispatchEvent(new Event('input',{bubbles:true}));await raf();
    };
    const ready=()=>engine().can_export&&engine().revision===frame().revision;
    await wait(ready,'start');
    const original=JSON.stringify(engine().manifest.configuration);
    const checkpoint=async cycle=>{
      await raf();await raf();
      const e=engine(),f=frame(),d=el('[data-undo]')?.dataset;
      if(JSON.stringify(e.manifest.configuration)!==original||!ready()||!api.live_bytes())throw Error('wrong checkpoint');
      await wait(()=>inFlight===0,'display drain');
      await window.record({cycle,live,created,jobs,inFlight,displays,displayBytes,bytes:api.live_bytes(),allocations:api.live_count(),
        capacity:e.capacity,active:e.active,undo:d?.undo,redo:d?.redo,source:d?.source,entries:f.entries,
        resident:f.residentBytes,inactive:f.inactiveBytes,target:f.targetBytes,heap:performance.memory.usedJSHeapSize});
    };
    for(let i=-20;i<n;i++){
      if(i%100===0)await checkpoint(i);
      const apply=i%5===0;
      const rev=engine().revision;
      if(assembly){
        await click('#edit-component');await click(i%2?'#fork-edit':'#shared-edit');
        if(i%4===0){
          await fill('#component-p1','width /');await click('#preview-component');
          await wait(()=>el('[role=alert]'),'invalid');
        }
        await fill('#component-p1',i%2?'148mm':'149mm');
        await click('#preview-component');
        if(i%5!==1)await wait(()=>el('#confirm-component:enabled'),'world');
        if(engine().can_export)throw Error('export enabled');
        await click(apply?'#confirm-component':'#cancel-component');
      }else{
        if(!el('#part-text'))await click('#row-size');
        if(i%4===0)await fill('#part-text','width /');
        await fill('#part-text','42mm');
        if(i%3===0)await fill('#part-text','43mm');
        if(i%5!==1)await wait(()=>document.body.innerText.includes('Temporary draft · display only'),'preview');
        if(engine().can_export)throw Error('export enabled');
        await click(apply?'#part-apply':'#part-cancel');
      }
      if(apply){
        await wait(()=>ready()&&engine().revision>rev,'commit');
        await click(assembly?'[data-undo] button':'#part-undo');
      }
      await wait(()=>ready()&&engine().revision===rev+(apply?2:0),'restore');
    }
    await checkpoint(n);
  },{assembly,n:Number(process.env.CYCLES||1000)});
  assert.deepEqual(errors,[]);
  console.log(report.checkpoints.at(-1));
}finally{await browser.close();server.close();}
