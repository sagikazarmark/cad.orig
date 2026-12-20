// Longer check using Playwright's browser input path, separate from the
// in-page synthetic events in bench.mjs. Run after building auto and the worker.
import {serve,session,ready,frames,diagnostics,pixels,args} from './browser05.mjs';
import fs from 'node:fs';
import assert from 'node:assert/strict';
import {performance} from 'node:perf_hooks';

const output=process.env.RESULTS||'out/interaction05';
fs.mkdirSync(output,{recursive:true});
const server=await serve();
const {page:p,browser,errors}=await session();
const result={date:new Date().toISOString(),args,browser:browser.version(),errors,scenes:[],edits:[],exports:[]};
const save=()=>fs.writeFileSync(output+'/interaction.json',JSON.stringify(result));
const stats=a=>{
  const sorted=a.slice().sort((x,y)=>x-y);
  return {n:a.length,median:(sorted[(a.length-1)>>1]+sorted[a.length>>1])/2,
    p95:sorted[Math.ceil(a.length*.95)-1],over50:a.filter(t=>t>50).length};
};
async function exercise(route) {
  await p.goto(server.root+'/auto/?'+route);await ready(p);await pixels(p);
  const adapter=await diagnostics(p);
  const c=await p.locator('canvas').boundingBox();
  const [start]=await frames(p);
  const scene={route,adapter,start,runs:[]};
  result.scenes.push(scene);
  for(let trial=0;trial<3;trial++){
    await p.getByText('Reset',{exact:true}).click();
    await p.waitForTimeout(300);
    await p.mouse.move(c.x+c.width/2,c.y+c.height/2);
    await p.mouse.down();
    await p.evaluate(()=>{
      const el=document.querySelector('[data-frame]');
      window.times=[];
      window.monitor=new MutationObserver(()=>window.times.push(JSON.parse(el.dataset.frame).submitted));
      window.monitor.observe(el,{attributes:true,attributeFilter:['data-frame']});
    });
    const t=performance.now();
    let moves=0;
    do {
      const x=Math.sin((performance.now()-t)/500);
      await p.mouse.move(c.x+c.width*(.5+.28*x),c.y+c.height/2);
      moves++;
    } while(performance.now()-t<10000);
    const elapsed=performance.now()-t;
    await p.mouse.up();
    await p.waitForTimeout(100);
    const times=await p.evaluate(()=>{window.monitor.disconnect();return window.times});
    const intervals=times.slice(1).map((v,i)=>v-times[i]);
    assert(intervals.length>0);
    const [frame]=await frames(p);
    assert.equal(frame.uploads,start.uploads);
    await p.waitForTimeout(500);
    assert.equal((await frames(p))[0].frames,frame.frames);
    scene.runs.push({elapsed,moves,intervals,summary:stats(intervals)});
    console.log(route,trial,scene.runs.at(-1).summary);
    save();
  }
}
try {
  await exercise('bench&gauges');
  await exercise('cad');
  for(let i=0;i<100;i++){
    const model=i%2?'nuc7':'nuc8';
    const rev=(await frames(p))[0].revision;
    const t=await p.evaluate(()=>performance.now());
    await p.selectOption('[name=model]',model);
    await p.waitForFunction(rev=>JSON.parse(document.querySelector('section').dataset.frame).revision>rev,rev);
    const [frame]=await frames(p);
    const {engine,ui}=await p.evaluate(()=>({
      engine:JSON.parse(document.querySelector('[data-engine]').dataset.engine),
      ui:window.testMemory?.buffer.byteLength
    }));
    assert.equal(engine.accepted,frame.revision);
    assert.equal(engine.manifest.inputs.model,model);
    assert.equal(frame.uploads,i+2);
    result.edits.push({model,revision:frame.revision,ui,worker:engine.capacity,
      fromInput:frame.submitted-t,fromDispatch:frame.submitted-engine.start,
      solid:engine.timings.solid,mesh:engine.timings.mesh,transfer:engine.transfer,
      decode:engine.decode,upload:frame.uploadMs});
  }
  for(const name of ['STEP','STL','GLB']){
    const t=performance.now();
    const [file]=await Promise.all([p.waitForEvent('download'),p.getByText(name,{exact:true}).click()]);
    const path=await file.path();
    const ms=performance.now()-t;
    const engine=JSON.parse(await p.locator('[data-engine]').getAttribute('data-engine'));
    result.exports.push({name,ms,bytes:fs.statSync(path).size,artifact:engine.artifact});
  }
  assert.deepEqual(errors,[]);
  result.pass=true;
} finally {
  save();await browser.close();server.close();
}
