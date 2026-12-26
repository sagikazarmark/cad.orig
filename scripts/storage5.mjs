// Real packaged bridge, synthetic records, new Chromium profile and origin.
import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const dist=process.argv[2]||'dist';
const glue=readFileSync(`${dist}/customizer/customizer.js`,'utf8');
const path=glue.match(/['"]\.\/(snippets\/[^'"]+\/store\.js)['"]/)[1];
const server=await serve(dist);
const {page,browser,errors}=await session();
try {
  await page.route(server.root+'/',r=>r.fulfill({contentType:'text/html',body:'<!doctype html>'}));
  await page.goto(server.root+'/');
  const counts=await page.evaluate(async path=>{
    const {Library}=await import('/customizer/'+path);
    const check=(ok,what)=>{if(!ok)throw Error(what);};
    const counts={strict:0,complete:0,abort:0,conflict:0};
    const tx=IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction=function(...args){
      const t=tx.apply(this,args);
      if(t.mode==='readwrite'){
        check(t.durability==='strict','weak durability');
        check([...t.objectStoreNames].join(',')==='index,projects','missing store');
        counts.strict++;
        t.addEventListener('complete',()=>counts.complete++);
        t.addEventListener('abort',()=>counts.abort++);
      }
      return t;
    };
    const store=new Library(indexedDB);
    const interrupt=new Library(indexedDB,t=>t.abort());
    const mutate=async (library,id,head,body,name,remove=false)=>{
      const before={...counts};
      try{
        const token=await library.change(id,head,body,name,remove);
        check(counts.complete===before.complete+1,'ack before completion');
        return token;
      }catch(error){
        check(counts.abort===before.abort+1,'failure before abort');
        if(error==='Conflict')counts.conflict++;
        throw error;
      }
    };
    const reject=async (pending,reason)=>{
      try{await pending;}catch(e){
        check(e===reason||e.message===reason,'unexpected error');return;
      }
      throw Error('unexpected write');
    };
    const snapshot=async()=>JSON.stringify([await store.list(),await store.load('a',false),await store.load('a',true)]);
    const first=await mutate(store,'a',null,'one','First');
    const head=await mutate(store,'a',first,'two','Second');
    check(head[0]==='two'&&head[1]===2,'current');
    check((await store.load('a',true))[0]==='one','previous');
    const before=await snapshot();
    await mutate(store,'a',head,'two','Second');
    check(await snapshot()===before,'identical save rotated recovery');
    for(const remove of [false,true]){
      for(const token of [['two',1],['other',2],null]){
        await reject(mutate(store,'a',token,'three','Third',remove),'Conflict');
        check(await snapshot()===before,'conflict mutated a store');
      }
      await reject(mutate(interrupt,'a',head,'three','Third',remove),'aborted');
      check(await snapshot()===before,'abort mutated a store');
    }
    const other=await mutate(store,'b',null,'another','Other');
    await mutate(store,'a',head,'','',true);
    await reject(mutate(store,'a',head,'three','Third'),'Conflict');
    await reject(store.load('a',false),'Missing or damaged local record');
    await reject(store.load('a',true),'No readable previous save');
    check(await store.list()===JSON.stringify(['b',[['b','Other']]]),'deleted wrong launcher');
    await mutate(store,'b',other,'','',true);
    check(await store.list()===JSON.stringify(['',[]]),'left stale launcher');
    return counts;
  },path);
  assert.deepEqual(counts,{strict:15,complete:6,abort:9,conflict:7});
  assert.deepEqual(errors,[]);
  console.log('IDB atomicity and durability passed:',counts);
}finally{
  await browser.close();
  server.close();
}
