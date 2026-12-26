// Fixture-only load/retention runs, separate from the creation journeys.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const [out,mode='bench',longFile]=process.argv.slice(2);
const history=mode==='history',soak=mode==='soak'||history;
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const p=await browser.newPage({viewport:{width:1280,height:800}});
p.setDefaultTimeout(20000);
p.on('pageerror',e=>console.error(e.message.slice(0,200)));
p.on('dialog',d=>d.accept(d.defaultValue()));
await p.addInitScript(()=>{
  Object.defineProperty(navigator,'gpu',{value:undefined});
  window.jobs=0;
  window.Worker=class extends Worker{
    postMessage(data,...rest){if(data.kind==='build')jobs++;super.postMessage(data,...rest);}
  };
});
const write=data=>fs.writeFileSync(out,JSON.stringify(data,null,2));
await p.exposeFunction('checkpoint',write);
try{
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
  const cold=await p.evaluate(()=>performance.now());
  const input=async path=>{
    await p.locator('#import').setInputFiles(path);
    await p.waitForFunction(()=>document.querySelector('#row-shift,#row-width')&&JSON.parse(document.querySelector('main').dataset.engine).can_export);
  };
  await input(soak?'examples/solid/common.json':'examples/solid/plate.json');
  await p.click('#projects');
  await p.getByText(soak?'New session':'New local project',{exact:true}).click();
  await p.locator('[data-document]').first().waitFor();
  if(soak&&!history)await p.getByText('Duplicate document',{exact:true}).click();
  if(!soak)await p.waitForFunction(()=>document.querySelector('#save-status').textContent==='Saved locally');
  await p.click('#close-projects');
  const series=async ({soak,cold,n,large,history})=>{
    const api=await import('./cad-studio.js');
    const el=s=>document.querySelector(s),now=()=>performance.now();
    const engine=()=>JSON.parse(el('main').dataset.engine);
    const frame=()=>JSON.parse(el('section[data-frame]')?.dataset.frame||'{}');
    const raf=()=>new Promise(r=>requestAnimationFrame(r));
    const until=async fn=>{
      const start=now();
      while(!fn()){if(now()-start>16000)throw Error(el('output').innerText);await raf();}
    };
    const ok=()=>engine().can_export&&frame().revision===engine().revision;
    await until(ok);
    const report={cold,ready:engine().ready,rows:[],checkpoints:[]};
    const click=s=>el(s).click();
    const set=async value=>{
      click(soak||large?'#row-shift':'#row-width');
      await until(()=>el('#part-text'));
      const t=now(),field=el('#part-text');
      field.value=value;
      field.dispatchEvent(new Event('input',{bubbles:true}));
      await until(()=>el('#part-apply'));
      return now()-t;
    };
    const commit=async (button='#part-apply',fail=false)=>{
      const old=engine().revision,start=now(),count=jobs;
      click(button);
      await until(()=>engine().revision>old&&(fail?engine().diagnostics?.[0]?.code==='build.empty':ok()));
      const time=now()-start,e=engine();
      if(!soak)await until(()=>el('#save-status').textContent==='Saved locally');
      return {time,save:now()-start,worker:e.build,solid:e.timings?.solid,jobs:jobs-count,
        dispatch:e.start-start,afterReply:start+time-e.received,decode:e.decode,validation:e.timings?.validation,
        mesh:e.timings?.mesh,packet:e.timings?.packet,encoding:e.encoding,volume:e.manifest?.parts[0]?.volume_mm3};
    };
    const checkpoint=async i=>{
      await raf();await raf();
      const e=engine(),f=frame(),d=el('.inputs').dataset;
      report.checkpoints.push({cycle:i,bytes:api.live_bytes?.(),allocations:api.live_count?.(),jobs,
        capacity:e.capacity,active:e.active,undo:d.undo,redo:d.redo,entries:f.entries,
        resident:f.residentBytes,inactive:f.inactiveBytes,heap:performance.memory?.usedJSHeapSize});
      await window.checkpoint(report);
    };
    const switchDoc=async()=>{
      click('#projects');await until(()=>el('[data-document][aria-pressed=false]'));
      await commit('[data-document][aria-pressed=false]');
      click('#close-projects');await until(()=>!el('#library'));
    };
    if(history){
      for(let i=-64;i<n;i++){
        if(i%100===0)await checkpoint(i);
        const x=i%2?5:6;
        await set(x+'mm');
        const r=await commit();
        if(Math.abs(r.volume-100*(10-x))>.001||r.jobs!==1)throw Error('wrong history result');
      }
      await checkpoint(n);
      return report;
    }
    for(let i=soak?-10:-2;i<n;i++){
      if(soak&&i%100===0)await checkpoint(i);
      const before=jobs;
      const input=await set(soak?'20mm':large?'6mm':'120mm');
      if(before!==jobs)throw Error('Draft scheduled work');
      const change=await commit('#part-apply',soak);
      if(soak){
        await set('5mm');await commit();await commit('#part-undo',true);
      }
      const undo=await commit('#part-undo');
      if(soak){await switchDoc();await switchDoc();}
      else if(i>=0)report.rows.push({input,change,undo});
    }
    await checkpoint(n);
    if(!soak&&!large){
      const count=jobs;
      for(let i=0;i<10;i++){
        await set((101+i)+'mm');click('#part-apply');await until(()=>!el('#part-apply'));
      }
      await until(ok);report.rapid={jobs:jobs-count,volume:engine().manifest.parts[0].volume_mm3};
      await until(()=>el('#save-status').textContent==='Saved locally');
    }
    return report;
  };
  const summary=await p.evaluate(series,{cold,soak,history,n:soak?Number(process.env.CYCLES||1000):20});
  if(soak)assert(summary.checkpoints.at(-1).bytes);
  if(!soak&&longFile){
    await p.locator('#import').setInputFiles(longFile);
    await p.waitForFunction(()=>JSON.parse(document.querySelector('main').dataset.engine).manifest?.configuration?.parameters?.history?.length===32);
    summary.large=await p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine).build);
    await p.waitForFunction(()=>document.querySelector('#save-status').textContent==='Saved locally');
    summary.long=await p.evaluate(series,{large:true,n:20});
    await p.click('#all-operations');
    await p.getByRole('button',{name:'Box',exact:true}).click();
    await p.click('#part-apply');
    await p.locator('.output [role=alert]').first().waitFor();
    assert.equal(await p.locator('.inputs').getAttribute('data-revision'),'44');
    await p.click('#part-cancel');
  }
  write(summary);console.log(mode,summary.checkpoints.at(-1));
}finally{await browser.close();server.close();}
