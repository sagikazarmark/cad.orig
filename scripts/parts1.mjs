// Enclosure detail: measure from captured browser events through CPU submission.
import {serve,session,frames,diagnostics} from './browser05.mjs';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const dir=process.env.RESULTS||'out/parts1';
await mkdir(dir,{recursive:true});
const server=await serve();
const {page:p,browser,errors}=await session({noGpu:process.env.NO_GPU==='1'});
const log={browser:browser.version(),errors,parts:[]};
try{
  await p.addInitScript(()=>{
    for(const ev of ['click','change']) document.addEventListener(ev,()=>window.start=performance.now(),true);
  });
  await p.goto(server.root+'/customizer/?model=enclosure&multi&debug');
  await p.waitForFunction(()=>document.querySelectorAll('section[data-frame]:not([data-frame=""])').length===3);
  log.device=await diagnostics(p);
  const before=await frames(p);
  for(let i=0;i<20;i++){
    const name=i%2?'lid':'base';
    await p.click(`[data-part="${name}"]`);
    await p.waitForFunction(id=>[...document.querySelectorAll('section')].every(s=>JSON.parse(s.dataset.frame).hit?.part===id),i%2);
    const end=await frames(p);
    const start=await p.evaluate(()=>window.start);
    const elapsed=end.map(f=>f.submitted-start);
    assert(elapsed.every(v=>v>=0));
    end.forEach((f,j)=>assert.equal(f.totalBytes,before[j].totalBytes));
    log.parts.push({name,elapsed,latest:Math.max(...elapsed)});
  }
  log.isolated=[];
  for(const name of ['base','lid']){
    const hide=p.locator('.part').getByRole('checkbox').nth(name==='base'?1:0);
    const prev=await frames(p);
    await hide.uncheck();
    await p.waitForFunction(ns=>[...document.querySelectorAll('section')].every((s,i)=>JSON.parse(s.dataset.frame).triangles<ns[i]),prev.map(f=>f.triangles));
    const [frame]=await frames(p);
    await p.selectOption('#target',name);
    const exports=[];
    for(const format of ['step','stl','3mf']){
      await p.selectOption('#format',format);
      const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#export')]);
      assert.equal(await dl.failure(),null);
      const state=await p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
      assert.equal(state.artifact.part,name);
      assert.equal(state.artifact.revision,before[0].revision);
      exports.push(state.artifact);
    }
    log.isolated.push({name,frame,exports});
    await hide.check();
    await p.waitForFunction(n=>[...document.querySelectorAll('section')].every(s=>JSON.parse(s.dataset.frame).triangles===n),prev[0].triangles);
  }
  assert.deepEqual(errors,[]);
  log.pass=true;
}finally{
  await writeFile(dir+'/parts.json',JSON.stringify(log,null,2));
  await browser.close();server.close();
}
