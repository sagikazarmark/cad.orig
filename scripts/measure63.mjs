import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const [out,part]=process.argv.slice(2);
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const p=await browser.newPage({viewport:{width:1280,height:800}});
p.setDefaultTimeout(15000);
p.on('dialog',d=>d.accept(d.defaultValue()));
await p.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
const report=[];
try{
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
  await p.locator('#import').setInputFiles(part);
  await p.locator('#extract-part').waitFor();
  await p.waitForFunction(()=>{
    const e=JSON.parse(document.querySelector('main')?.dataset.engine||'{}');
    return e.can_export&&JSON.parse(document.querySelector('[data-frame]')?.dataset.frame||'{}').revision===e.accepted;
  });
  for(let i=-2;i<20;i++){
    const row={};
    for(const action of ['Duplicate','Undo']){
      const b=p.getByRole('button',{name:action,exact:true});
      const before=await p.evaluate(()=>[performance.now(),JSON.parse(document.querySelector('main').dataset.engine).revision]);
      await b.click();
      const data=await p.waitForFunction(([start,rev])=>{
        const e=JSON.parse(document.querySelector('main').dataset.engine);
        const f=JSON.parse(document.querySelector('[data-frame]')?.dataset.frame||'{}');
        return e.can_export&&e.accepted>rev&&f.revision===e.accepted &&
          {time:f.submitted-start,worker:e.build,cache:e.manifest.cache,instances:e.manifest.instances.length,entries:f.entries};
      },before);
      row[action]=await data.jsonValue();
      assert.equal(row[action].instances,action==='Undo'?1:2);
      assert.equal(row[action].cache.solid_builds,0);
    }
    if(i>=0)report.push(row);
  }
  fs.writeFileSync(out,JSON.stringify(report,null,2));
  for(const k of ['Duplicate','Undo'])console.log(k,report.map(r=>r[k].time).sort((a,b)=>a-b)[18]);
}finally{await browser.close();server.close();}
