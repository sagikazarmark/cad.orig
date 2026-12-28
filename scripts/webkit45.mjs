// WPE WebKit: keep the loopback origin and disposable profile across launches.
import assert from 'node:assert/strict';
import {backupName,plateName} from './download-names.mjs';
import fs from 'node:fs';
import {resolve} from 'node:path';
import {webkit} from 'playwright';
import {serve} from './browser05.mjs';

fs.mkdirSync('out',{recursive:true});
const profile=fs.mkdtempSync(resolve('out/webkit45-'));
const server=await serve(process.env.DIST);
let context;
async function restart(){
  await context?.close();
  context=await webkit.launchPersistentContext(profile,{
    executablePath:process.env.WEBKIT,headless:true,acceptDownloads:true,
    viewport:{width:1440,height:960}
  });
  return context.pages()[0]||await context.newPage();
}
const button=(page,name)=>page.getByRole('button',{name,exact:true});
const status=(page,text='Saved locally')=>page.locator('#save-status').filter({hasText:text}).waitFor();
async function open(page,route=''){
  await page.goto(`${server.root}/customizer/${route}`);
  await page.click('#projects');
  await page.locator('#library').waitFor();
  if(!route)await status(page);
}
async function backup(page){
  const [file]=await Promise.all([page.waitForEvent('download'),page.click('#backup')]);
  assert.match(file.suggestedFilename(),backupName);
  return JSON.parse(fs.readFileSync(await file.path()));
}
async function record(page,id){
  return page.evaluate(async id=>{
    const request=req=>new Promise((resolve,reject)=>{
      req.onsuccess=()=>resolve(req.result);
      req.onerror=()=>reject(req.error);
    });
    const db=await request(indexedDB.open('part-studio'));
    try{return await request(db.transaction('projects').objectStore('projects').get(id));}
    finally{db.close();}
  },id);
}
try{
  const start=await restart();
  const version=context.browser().version();
  start.on('dialog',dialog=>dialog.accept(dialog.defaultValue()));
  if(process.env.PREPARE55){
    const {prepare}=await import('./cross55.mjs');
    let first;
    for(const page of [start,null]){
      const current=page||await restart();
      first=await prepare((fn,arg)=>current.evaluate(fn,arg),route=>current.goto(server.root+'/customizer/'+route),
        ()=>current.setViewportSize({width:390,height:844}),key=>current.press('#copy-4',key),
        async()=>{
          const [dl]=await Promise.all([current.waitForEvent('download'),current.click('#export-plate')]);
          assert.match(dl.suggestedFilename(),plateName);
          return dl.path();
        },first);
    }
    console.log('WebKit',version);
  }else{
  await open(start,process.env.GRID5?'?model=gridfinity-layout':'?model=modular-subrack');
  await button(start,'New local project').click();
  await status(start);
  await button(start,'Duplicate document').click();
  await status(start);
  const first=await backup(start);
  assert.equal(first.documents.length,2);
  const [a,b]=first.documents;
  assert.notEqual(a.id,b.id);
  assert.equal(first.active,b.id);
  assert.deepEqual(a.design,JSON.parse(fs.readFileSync(process.env.GRID5?'examples/gridfinity-layout.json':'examples/subrack.json')));
  assert.deepEqual(b.design,a.design);
  const saved=await record(start,first.id);
  assert.deepEqual(JSON.parse(saved.body),first);

  const stale=await restart();
  await open(stale);
  assert.deepEqual(await backup(stale),first);
  assert.deepEqual(await record(stale,first.id),saved);
  const writer=await context.newPage();
  await open(writer);
  await button(writer,'Move first').click();
  await status(writer);
  const winner=await backup(writer);
  assert.deepEqual(winner,{...first,documents:[b,a]});
  const changed=await record(writer,first.id);
  assert.equal(changed.revision,saved.revision+1);
  assert.equal(changed.previous,saved.body);
  assert.deepEqual(JSON.parse(changed.body),winner);

  await stale.bringToFront();
  await stale.locator('[data-document]').first().click();
  await status(stale,'Conflict');
  assert.deepEqual(await backup(stale),{...first,active:a.id});
  await status(stale,'Conflict');
  assert.deepEqual(await record(stale,first.id),changed);
  const reopened=await restart();
  await open(reopened);
  assert.deepEqual(await backup(reopened),winner);
  assert.deepEqual(await record(reopened,first.id),changed);
  if(process.env.GRID5){
    await reopened.click('#close-projects');
    await reopened.click('#cell-0-1');
    await button(reopened,'Column +').click();await status(reopened);
    const updated=JSON.parse((await record(reopened,first.id)).body);
    assert.equal(updated.documents[0].design.parameters.bins[2].bin.columns,2);
  }
  console.log('WebKit',version,'two restarts, stale writer, rescue, winning backup and previous save passed');
  }
}finally{
  await context?.close();
  server.close();
  fs.rmSync(profile,{recursive:true,force:true});
}
