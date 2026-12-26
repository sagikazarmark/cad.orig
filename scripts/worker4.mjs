// Bypass UI preflight: test the public worker interface with untrusted fields.
import {serve,session} from './browser05.mjs';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const server=await serve(process.argv[2]||'dist');
const {page,browser,errors}=await session({noGpu:true});
const source=JSON.parse(fs.readFileSync('examples/subrack.json'));
const fork=JSON.parse(fs.readFileSync('examples/subrack-fork.json'));
try {
  await page.route('**/worker-test',route=>route.fulfill({
    contentType:'text/html',body:'<!doctype html><link rel="icon" href="data:,">'
  }));
  await page.goto(server.root+'/worker-test');
  const result=await page.evaluate(async ({source,fork})=>{
    const worker=new Worker('/customizer/engine-worker.js',{type:'module'});
    let revision=0,request=0;
    function send(kind,fields={}){
      if(kind==='build')revision++;
      return new Promise((resolve,reject)=>{
        worker.onerror=e=>reject(Error(e.message));
        worker.onmessage=({data})=>{
          if(data.trap || data.request!==request || data.revision!==revision)return reject(Error('bad ticket or trap'));
          resolve(JSON.parse(data.meta));
        };
        worker.postMessage({kind,revision,request:++request,epoch:1,protocol:1,...fields});
      });
    }
    const build=d=>send('build',{design:JSON.stringify(d)});
    const result={start:(await send('start')).kind,invalid:[]};
    for(const patch of [{slot:4},{slot:6.5},{retention:'Q'},{retention:'P'},{id:'a'}]){
      const d=structuredClone(source);
      Object.assign(d.parameters.bays[1],patch);
      const r=await build(d);
      result.invalid.push([r.kind,r.diagnostics?.[0]?.path]);
    }
    const initial=JSON.parse((await build(source)).manifest);
    result.oversize=(await send('export',{ext:'prototype'})).kind;
    source.parameters.bays[1].slot++;
    const moved=JSON.parse((await build(source)).manifest);
    result.warm=moved.cache;
    const standalone=JSON.parse((await build(fork)).manifest);
    result.same=JSON.stringify(initial.instances)===JSON.stringify(standalone.instances);
    fork.parameters.definitions[1].reference=false;
    result.reference=(await build(fork)).diagnostics[0].code;
    worker.terminate();
    return result;
  },{source,fork});
  assert.equal(result.start,'ready');
  assert.deepEqual(result.invalid,['slot','slot','retention','retention','id'].map(k=>['modeling','/bays/1/'+k]));
  assert.equal(result.oversize,'error');
  assert.equal(result.reference,'assembly.reference');
  assert.equal(result.warm.solid_builds,0);
  assert.equal(result.warm.mesh_hits,8);
  assert(result.same);
  assert.deepEqual(errors,[]);
  fs.writeFileSync(`${process.env.RESULTS||'out/m4'}/worker.json`,JSON.stringify(result,null,2)+'\n');
}finally{await browser.close();server.close();}
