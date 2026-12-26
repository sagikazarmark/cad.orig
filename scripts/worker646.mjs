// Compare the worker protocol and geometry bytes without mounting either UI.
import {serve,session} from './browser05.mjs';
import {readFileSync,appendFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const [original,candidate,output]=process.argv.slice(2);
const source=JSON.parse(readFileSync('examples/subrack.json'));
writeFileSync(output,'',{flag:'wx'});
let reference;
for(const [index,root] of [original,candidate].entries()){
  const server=await serve(root);
  const {browser,page,errors}=await session({noGpu:true});
  try{
    await page.route('**/worker-test',route=>route.fulfill({
      contentType:'text/html',body:'<!doctype html><link rel="icon" href="data:,">'}));
    await page.goto(server.root+'/worker-test');
    await page.exposeFunction('record',row=>appendFileSync(output,JSON.stringify({index,...row})+'\n'));
    const hashes=await page.evaluate(async ({source,app})=>{
      const worker=new Worker(`/${app}/engine-worker.js`,{type:'module'});
      const hashes=[];
      let request=0;
      const send=kind=>new Promise((resolve,reject)=>{
        worker.onerror=e=>reject(Error(e.message));
        worker.onmessage=({data})=>{
          if(data.request!==request || data.trap || data.revision!==request)reject(Error('worker ticket'));
          else resolve({meta:JSON.parse(data.meta),bytes:data.bytes});
        };
        worker.postMessage({kind,revision:++request,request,epoch:1,protocol:1,design:JSON.stringify(source)});
      });
      try{
        if((await send('start')).meta.kind!=='ready')throw Error('worker initialization');
        const slot=source.parameters.bays[1].slot;
        for(let i=-20;i<=1500;i++){
          source.parameters.bays[1].slot=slot+Math.abs(i%2);
          const {meta,bytes}=await send('build');
          if(meta.kind!=='preview'||!bytes?.length)throw Error(`worker build ${i}: ${meta.kind}`);
          const {cache}=JSON.parse(meta.manifest);
          if(i>=0 && (cache.solid_builds || cache.mesh_misses))throw Error(`unexpected cache miss ${i}`);
          if(i>=0 && (i%100===0 || i===1)){
            const hash=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),
              x=>x.toString(16).padStart(2,'0')).join('');
            hashes.push(hash);
            await window.record({i,hash,capacity:meta.capacity,bytes:bytes.length,cache,time:performance.now()});
          }
        }
      }finally{worker.terminate();}
      return hashes;
    },{source,app:process.env.ARCHIVED_646==='1'?'studio':'customizer'});
    assert.deepEqual(errors,[]);
    if(index)assert.deepEqual(hashes,reference);
    else reference=hashes;
    console.log(browser.version(),index,hashes.length,'checkpoints');
  }finally{await browser.close();server.close();}
}
