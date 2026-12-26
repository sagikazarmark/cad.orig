// Use the original CLI inputs in both worker protocols. Only retained builds can export.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';

const root=process.argv[2];
const text=name=>readFileSync(join(root,name+'.json'),'utf8');
const {accepted,rejected}=JSON.parse(text('cases'));
assert.equal(Object.keys(accepted).length,16);
const inputs=Object.fromEntries([...Object.keys(accepted),...Object.keys(rejected)].map(k=>[k,text(k)]));
const server=await serve(process.env.DIST);
const {page,browser,errors}=await session({noGpu:true});
try {
  await page.route(server.root+'/',r=>r.fulfill({contentType:'text/html',body:'<!doctype html><link rel="icon" href="data:,">'}));
  await page.goto(server.root+'/');
  await page.exposeFunction('saveStep',(app,key,bytes)=>{
    assert(['cad-studio','customizer'].includes(app) && Object.hasOwn(accepted,key));
    writeFileSync(join(root,`${app}-${key}.step`),Buffer.from(bytes),{flag:'wx'});
  });
  const report={};
  for(const app of ['customizer','cad-studio']) for(const kind of ['build','display-v1']){
    const result=await page.evaluate(async({app,kind,inputs,accepted})=>{
      const worker=new Worker(`/${app}/engine-worker.js`,{type:'module'});
      const require=(ok,msg)=>{if(!ok)throw Error(`${app} ${kind}: ${msg}`);};
      let revision=0,request=0;
      const send=(kind,fields={},rev=revision)=>new Promise((resolve,reject)=>{
        const timer=setTimeout(()=>reject(Error(`Timed out: ${kind} r${rev}`)),15000);
        const ticket={protocol:1,kind,epoch:1,revision:rev,request:++request};
        worker.onerror=e=>reject(Error(e.message));
        worker.onmessage=({data})=>{
          clearTimeout(timer);
          try{
            for(const k of ['epoch','revision','request'])require(data[k]===ticket[k],k);
            require(!data.trap,data.trap);
            const meta=JSON.parse(data.meta);
            require(meta.protocol===1,'wrong protocol');
            resolve({...meta,bytes:data.bytes});
          }catch(e){reject(e);}
        };
        worker.postMessage({...ticket,...fields});
      });
      const artifact=rev=>send('export',{ext:'step',part:'root'},rev);
      async function deny(rev){
        const a=await artifact(rev);
        require(a.kind==='error'&&!a.bytes&&!a.manifest,'unexpected export');
      }
      const failures={},builds={};
      try{
        require((await send('start')).kind==='ready','startup');
        for(const [key,design] of Object.entries(inputs)){
          const prior=revision++;
          const r=await send(kind,{design,fine:false});
          await deny(prior);
          if(!accepted[key]){
            require(r.kind==='modeling'&&!r.bytes&&!r.manifest,key);
            failures[key]=r.diagnostics[0];
            await deny(revision);
            continue;
          }
          require(r.kind==='preview'&&r.bytes?.length,key+': '+JSON.stringify(r.diagnostics));
          const m=JSON.parse(r.manifest);
          require(m.parts.length===1&&m.revision===revision,key);
          const [part]=m.parts;
          builds[key]={design:m.configuration,volume:part.volume_mm3,bounds:part.bounds,capacity:r.capacity};
          if(kind==='build'){
            const a=await artifact(revision);
            require(a.kind==='artifact'&&a.bytes?.length,'missing STEP');
            await window.saveStep(app,key,[...a.bytes]);
          }else await deny(revision);
        }
        ++revision;
        const recovery=await send(kind,{design:inputs['8-90'],fine:false});
        require(recovery.kind==='preview'&&recovery.bytes.length,'failed recovery');
        return {builds,failures,recovered:JSON.parse(recovery.manifest).configuration};
      }finally{worker.terminate();}
    },{app,kind,inputs,accepted});
    assert.deepEqual(result.failures,rejected);
    assert.deepEqual(result.recovered,JSON.parse(inputs['8-90']));
    for(const [key,c] of Object.entries(accepted)){
      const row=result.builds[key];
      assert.deepEqual(row.design,JSON.parse(inputs[key]));
      assert(Math.abs(row.volume-c.volume)<=.001,key);
      const bounds=row.bounds.flat();
      assert.equal(bounds.length,6);
      assert(bounds.every((x,i)=>Math.abs(x-c.bounds.flat()[i])<=.0001),key);
    }
    report[`${app}-${kind}`]=result;
    console.log(app,kind,Object.keys(accepted).length,'accepted',Object.keys(rejected).length,'refused');
  }
  assert.deepEqual(errors,[]);
  writeFileSync(join(root,'workers.json'),JSON.stringify(report,null,2),{flag:'wx'});
}finally{
  await browser.close();
  server.close();
}
