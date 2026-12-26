// Real CAD Studio worker and installed bindgen module in disposable Chromium.
import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const root=process.argv[2], dist=process.env.DIST||'dist';
const server=await serve(dist);
const {page,browser}=await session({noGpu:true});
const read=f=>fs.readFileSync(`${root}/${f}`,'utf8');
const errors=JSON.parse(read('errors.json'));
const docs=Object.fromEntries(fs.readdirSync(`${root}/designs`).map(f=>[f.slice(0,-5),read('designs/'+f)]));
const bad=Object.fromEntries(Object.keys(errors).map(k=>[k,read(k+'.invalid')]));
const plan=JSON.parse(read('plan/project.cadproject.json')).documents[0].plan;
const out=`${root}/worker`;
fs.mkdirSync(out);
try {
  await page.route(server.root+'/',r=>r.fulfill({contentType:'text/html',body:'<!doctype html>'}));
  await page.goto(server.root+'/');
  await page.exposeFunction('save',(file,bytes)=>{
    assert.match(file,/^[a-z]+\.(step|stl|3mf)$/);
    fs.writeFileSync(out+'/'+file,Buffer.from(bytes),{flag:'wx'});
  });
  const report=await page.evaluate(async ({docs,bad,errors,plan})=>{
    const check=(ok,message)=>{if(!ok)throw Error(message);};
    let worker,epoch=0,request=0,revision=0;
    const now=()=>performance.now();
    const call=(kind,extra={})=>new Promise((resolve,reject)=>{
      const start=now(),ticket={kind,epoch,revision,request:++request,protocol:1};
      const timer=setTimeout(()=>reject(Error('worker timeout')),20000);
      worker.onmessage=({data})=>{
        clearTimeout(timer);
        if(data.trap||data.epoch!==epoch||data.revision!==revision||data.request!==request)
          return reject(Error(data.trap||'wrong ticket'));
        const meta=JSON.parse(data.meta);
        resolve({...meta,bytes:data.bytes,elapsed:now()-start});
      };
      worker.onerror=e=>reject(Error(e.message));
      worker.postMessage({...ticket,...extra});
    });
    const start=async()=>{
      worker?.terminate();epoch++;
      worker=new Worker('/cad-studio/engine-worker.js',{type:'module'});
      const reply=await call('start');
      check(reply.kind==='ready',JSON.stringify(reply));
      return reply.elapsed;
    };
    const build=async name=>{
      ++revision;
      const design=docs[name]??bad[name];
      const r=await call('build',{design});
      if(errors[name]){
        check(r.kind==='modeling'&&r.diagnostics[0].code===errors[name],name+JSON.stringify(r));
        check((await call('export',{ext:'step',part:'root'})).kind==='error','stale artifact');
        return {name,error:r.diagnostics[0].code,capacity:r.capacity,elapsed:r.elapsed};
      }
      check(r.kind==='preview'&&r.bytes.length>0,name+': '+(r.message||JSON.stringify(r.diagnostics)));
      const m=JSON.parse(r.manifest);
      check(m.parts.length===1&&m.parts[0].id==='root'&&m.instances.length===1&&m.revision===revision,'inventory');
      return {name,...m.timings_ms,encoding:r.encoding,elapsed:r.elapsed,capacity:r.capacity,
        scene:r.bytes.length,volume:m.parts[0].volume_mm3,input:design.length};
    };
    const cold=await start(), first=await build('plate'), cases=[];
    for(const name of Object.keys(docs)){
      cases.push(await build(name));
      for(const ext of ['step','stl','3mf']){
        const r=await call('export',{ext,part:'root'});
        check(r.kind==='artifact',r.message);
        await window.save(name+'.'+ext,[...r.bytes]);
      }
      if(name==='plate'){
        const r=await call('export',{ext:'plate',part:JSON.stringify([plan,1])});
        check(r.kind==='artifact',r.message);
        await window.save('planned.3mf',[...r.bytes]);
      }
    }
    for(const name of Object.keys(bad))cases.push(await build(name));
    const recovered=await build('common');
    const samples=[];
    for(let i=0;i<20;i++){
      for(const name of ['plate','wide','diameter','suppressed','restored','wider','walls','larger','moved','long','disjoint','common']){
        samples.push(await build(name));
      }
    }
    const restart=await start(),fresh=await build('plate');
    check(fresh.volume===first.volume,'restart');
    worker.terminate();
    return {cold,first,cases,recovered,samples,restart,fresh};
  },{docs,bad,errors,plan});
  fs.writeFileSync(root+'/worker.json',JSON.stringify(report,null,2));
  console.log(browser.version(),report.cases.length,'cases,',report.samples.length,'warm jobs, restart passed');
} finally {
  await browser.close();server.close();
}
