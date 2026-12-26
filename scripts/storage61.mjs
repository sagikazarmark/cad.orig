// One private profile; serve both builds on the same origin, never the user's.
import {serve,args} from './browser05.mjs';
import {observe} from './gestures3.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
const root=resolve(process.argv[2]), dist=resolve(process.env.DIST||'dist');
const profile=fs.mkdtempSync(root+'/synthetic-');
const server=await serve(dist);
let context,p;
const open=async()=>{if(!await p.locator('#library').count())await p.click('#projects');};
const ready=()=>p.waitForFunction(()=>probe.engine()?.can_export);
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
async function start(route='',previous){
  // Only the optional preserved pre-v1 reader uses its historical entry point.
  const folder=previous?resolve(previous):dist;
  const app=previous?'studio':'cad-studio';
  await context?.close();
  context=await chromium.launchPersistentContext(profile,{executablePath:process.env.CHROME,args,viewport:{width:1440,height:960}});
  await context.addInitScript(observe);
  await context.addInitScript(()=>{
    Object.defineProperty(navigator,'gpu',{value:undefined});
    window.Worker=class extends Worker{
      constructor(...a){
        super(...a);
        this.addEventListener('message',e=>{
          if(!window.trapNext||JSON.parse(e.data.meta||'{}').kind!=='preview')return;
          e.stopImmediatePropagation();
          window.trapNext=false;
          const {epoch,revision,request}=e.data;
          this.dispatchEvent(new MessageEvent('message',{data:{epoch,revision,request,trap:'synthetic WASM trap'}}));
        });
      }
    };
  });
  p=await context.newPage();
  p.on('dialog',d=>d.accept());
  p.setDefaultTimeout(18000);
  p.on('pageerror',e=>console.error(e.message.slice(0,200)));
  await p.route('**/*',r=>{
    const url=new URL(r.request().url());
    const file=resolve(folder,'.'+url.pathname+(url.pathname.endsWith('/')?'index.html':''));
    if(url.origin!==server.root||!file.startsWith(folder+'/')||!fs.existsSync(file))return r.abort();
    return r.fulfill({path:file,headers:{'Cache-Control':'no-store'}});
  });
  await p.goto(`${server.root}/${app}/?debug${route}`);
  await p.locator('#projects').waitFor();
}
async function backup(){
  await open();
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#backup')]);
  return JSON.parse(fs.readFileSync(await dl.path()));
}
const record=id=>p.evaluate(async id=>{
  const done=r=>new Promise((resolve,reject)=>{r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error);});
  const db=await done(indexedDB.open('part-studio'));
  try{return await done(db.transaction('projects').objectStore('projects').get(id));}
  finally{db.close();}
},id);
try {
  await start('&model=solid-part');
  await ready();
  await p.getByText(/Read-only preview/).waitFor();
  assert.equal(await p.locator('#create, #new-part, #part-apply').count(),0);
  await open();
  await p.getByLabel('Import project',{exact:true}).setInputFiles(root+'/v1/project.cadproject.json');
  await saved();await ready();
  const original=await backup();
  assert.equal(original.documents.length,2);
  await p.locator('[data-document]').nth(1).click();
  await saved();
  await p.waitForFunction(()=>probe.engine()?.diagnostics?.some(d=>d.code==='build.empty'));
  assert.equal(await p.evaluate(()=>probe.engine().can_export),false);
  const failed=await backup();
  assert.deepEqual(failed.documents,original.documents);
  assert.equal(failed.active,failed.documents[1].id);
  await start();
  await p.waitForFunction(()=>probe.engine()?.diagnostics?.some(d=>d.code==='build.empty'));
  assert.deepEqual(await backup(),failed);
  await p.evaluate(()=>{window.trapNext=true;});
  await p.locator('[data-document]').first().click();
  await p.waitForFunction(()=>!window.trapNext&&document.querySelector('output')?.innerText.includes('Restart CAD'));
  assert.equal(await p.evaluate(()=>probe.engine().can_export),false);
  await p.click('#restart');
  await ready();await saved();
  assert.deepEqual(await backup(),original);
  const before=await record(original.id);
  assert(before);
  if(process.env.PRE_DIST){
    await start('',process.env.PRE_DIST);
    await ready();await open();
    await p.getByText(/model\.unknown/).first().waitFor();
    assert.deepEqual(await record(original.id),before);
    await start();await ready();
    assert.deepEqual(await backup(),original);
    console.log('Old reader refusal: IndexedDB record including recovery unchanged');
  }
  await p.getByLabel('Import project',{exact:true}).setInputFiles(root+'/plan/project.cadproject.json');
  await p.waitForFunction(()=>document.querySelectorAll('[data-document]').length===1);
  await saved();await ready();
  const planned=await backup();
  assert.equal(planned.project_version,2);
  await start();await ready();
  assert.deepEqual(await backup(),planned);
  console.log('CAD Studio discovery, failed-intent backup, close/reopen, trap, restart and v2 plan passed');
} catch(e){
  console.error((await p.locator('body').innerText()).slice(0,1150));
  throw e;
} finally {
  await context?.close();server.close();
}
