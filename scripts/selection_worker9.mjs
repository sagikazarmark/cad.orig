// DIST=/path/to/dist node scripts/selection_worker9.mjs DIR (after selection9.py).
// Retained exports: DIR/{customizer,cad-studio}-KEY.{step,3mf} for each accepted KEY.
// The two recovery builds also save APP-KEY-repeat.{step,3mf}.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';

const root=process.argv[2];
const text=key=>readFileSync(join(root,`${key}.json`),'utf8');
const {accepted,rejected}=JSON.parse(text('cases'));
const inputs=Object.fromEntries([...Object.keys(accepted),...Object.keys(rejected)].map(k=>[k,text(k)]));
const apps=['customizer','cad-studio'];
const artifact=(app,key,ext)=>join(root,`${app}-${key}.${ext}`);

async function exercise({app,kind,inputs,accepted}){
  const worker=new Worker(`/${app}/engine-worker.js`,{type:'module'});
  const check=(ok,message)=>{if(!ok)throw Error(`${app} ${kind}: ${message}`);};
  let revision=0,request=0,lastGood=0;
  const send=(op,fields={},rev=revision)=>new Promise((resolve,reject)=>{
    const ticket={protocol:1,kind:op,epoch:1,revision:rev,request:++request};
    const timer=setTimeout(()=>reject(Error(`Timed out: ${op} r${rev}`)),15000);
    worker.onerror=e=>{clearTimeout(timer);reject(Error(e.message));};
    worker.onmessage=({data})=>{
      clearTimeout(timer);
      try{
        for(const k of ['epoch','revision','request'])check(data[k]===ticket[k],k);
        check(!data.trap,data.trap);
        const meta=JSON.parse(data.meta);
        check(meta.protocol===ticket.protocol,'protocol');
        resolve({...meta,bytes:data.bytes});
      }catch(e){reject(e);}
    };
    worker.postMessage({...ticket,...fields});
  });
  async function deny(rev,ext){
    const a=await send('export',{ext},rev);
    check(a.kind==='error'&&!a.bytes&&!a.manifest,`unexpected ${ext} r${rev}`);
  }
  const failures={},builds={};
  async function build(key,repeat=false){
    ++revision;
    const r=await send(kind,{design:inputs[key],fine:false});
    await deny(lastGood,'step');
    if(!Object.hasOwn(accepted,key)){
      check(r.kind==='modeling'&&!r.bytes&&!r.manifest,key);
      failures[key]=r.diagnostics;
      await deny(revision,'3mf');
      return;
    }
    check(r.kind==='preview'&&r.bytes?.length,`${key}: ${JSON.stringify(r.diagnostics)}`);
    const m=JSON.parse(r.manifest);
    check(m.revision===revision&&m.parts.length===1&&m.instances.length===1,key);
    const c=accepted[key];
    check(Object.hasOwn(m,'selection_source')===Object.hasOwn(c,'selection_source')
          &&m.selection_source===c.selection_source,`${key}: selection source`);
    const [part]=m.parts;
    const row={design:m.configuration,volume:part.volume_mm3,bounds:part.bounds,
               cache:m.cache,source:m.selection_source,capacity:r.capacity};
    lastGood=revision;
    if(kind==='build'){
      for(const ext of ['step','3mf']){
        const a=await send('export',{ext});
        check(a.kind==='artifact'&&a.ext===ext&&a.bytes?.length,`${key}: missing ${ext}`);
        await window.saveExport(app,key,ext,[...a.bytes],repeat);
      }
    }else{
      await deny(revision,'step');
      await deny(revision,'3mf');
    }
    return row;
  }
  try{
    check((await send('start')).kind==='ready','startup');
    for(const key of Object.keys(inputs)){
      const row=await build(key);
      if(row)builds[key]=row;
    }
    // Revisit a cached assembly after the invalid snapshot, then a repaired standalone part.
    const warm=await build('assembly-inactive-100',true);
    const recovered=await build('recovered-80',true);
    return {builds,failures,warm,recovered};
  }finally{worker.terminate();}
}

const server=await serve(process.env.DIST);
const {page,browser,errors}=await session({noGpu:true});
try{
  await page.route(server.root+'/',r=>r.fulfill({contentType:'text/html',body:'<!doctype html><link rel="icon" href="data:,">'}));
  await page.goto(server.root+'/');
  await page.exposeFunction('saveExport',(app,key,ext,bytes,repeat)=>{
    assert(apps.includes(app)&&Object.hasOwn(accepted,key)&&['step','3mf'].includes(ext));
    const path=artifact(app,key,ext);
    const data=Buffer.from(bytes);
    if(repeat&&ext==='3mf')assert(data.equals(readFileSync(path)),path);
    writeFileSync(repeat?artifact(app,`${key}-repeat`,ext):path,data,{flag:'wx'});
  });
  const report={};
  for(const app of apps)for(const kind of ['build','display-v1']){
    const result=await page.evaluate(exercise,{app,kind,inputs,accepted});
    assert.deepEqual(result.failures,Object.fromEntries(Object.entries(rejected).map(([k,d])=>[k,[d]])));
    for(const [key,c] of Object.entries(accepted)){
      const row=result.builds[key];
      assert.deepEqual(row.design,JSON.parse(inputs[key]),key);
      assert(Math.abs(row.volume-c.volume)<.001,key);
      const bounds=row.bounds.flat();
      assert.equal(bounds.length,6);
      assert(bounds.every((x,i)=>Math.abs(x-c.bounds.flat()[i])<.0001),key);
      if(row.design.model==='assembly')assert.equal(row.cache.solid_builds,1,key);
      if(kind==='build'&&c.control){
        const print=k=>readFileSync(artifact(app,k,'3mf'));
        assert(print(key).equals(print(c.control)),key);
      }
    }
    assert.equal(result.warm.cache.solid_hits,1);
    assert.deepEqual(result.warm.design,JSON.parse(inputs['assembly-inactive-100']));
    assert.deepEqual(result.recovered.design,JSON.parse(inputs['recovered-80']));
    report[`${app}-${kind}`]=result;
    console.log(app,kind,Object.keys(result.builds).length,'accepted',Object.keys(rejected).length,'refused');
  }
  assert.deepEqual(errors,[]);
  writeFileSync(join(root,'workers.json'),JSON.stringify(report,null,2),{flag:'wx'});
}finally{
  await browser.close();
  server.close();
}
