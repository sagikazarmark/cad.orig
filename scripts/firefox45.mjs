// Stock Firefox: one disposable profile, two separate browser processes.
import {serve} from './browser05.mjs';
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {setTimeout as delay} from 'node:timers/promises';
import {resolve} from 'node:path';
import fs from 'node:fs';
import assert from 'node:assert/strict';

fs.mkdirSync('out',{recursive:true});
const profile=fs.mkdtempSync(resolve('out/firefox45-'));
const server=await serve(process.env.DIST);
const driver=spawn(process.env.GECKODRIVER||'geckodriver',['--port','0'],{stdio:['ignore','pipe','inherit']});
const lines=createInterface({input:driver.stdout});
async function until(label,check){
  const end=Date.now()+30000;
  while(Date.now()<end){
    const result=await check();
    if(result)return result;
    await delay(100);
  }
  throw Error(`Timeout: ${label}`);
}
try{
  const address=await new Promise((ok,fail)=>{
    driver.on('error',fail);
    driver.on('exit',code=>fail(Error(`geckodriver exited: ${code}`)));
    lines.on('line',line=>{
      const m=line.match(/Listening on (127\.0\.0\.1:\d+)/);
      if(m)ok(m[1]);
    });
  });
  let url;
  async function request(path,data,method='POST'){
    const response=await fetch(url+path,{method,signal:AbortSignal.timeout(30000),
      headers:{'Content-Type':'application/json'},body:JSON.stringify(data)});
    const {value}=await response.json();
    if(!response.ok)throw Error(`${path}: ${value.error}`);
    return value;
  }
  const run=(fn,...args)=>request('/execute/sync',{script:`return (${fn})(...arguments)`,args});
  const click=name=>run(text=>[...document.querySelectorAll('button')]
    .find(el=>el.textContent.trim()===text).click(),name);
  const status=async text=>{
    try {
      await until(text,()=>run(s=>document.querySelector('#save-status')?.textContent.includes(s),text));
    }catch(error){
      console.error(await run(()=>({
        status:document.querySelector('#save-status')?.textContent,
        documents:document.querySelectorAll('[data-document]').length,
        listed:[...document.querySelectorAll('#library button')].some(b=>b.textContent==='Previous save')
      })));
      throw error;
    }
  };
  const open=async route=>{
    await request('/url',{url:server.root+'/customizer/'+route});
    await until('Studio',()=>run(()=>!!document.querySelector('#projects')));
    await run(()=>document.querySelector('#projects').click());
    await until('project panel',()=>run(()=>!!document.querySelector('#library')));
  };
  const download=async()=>{
    const file=profile+'/private.cadproject.json';
    await run(()=>document.querySelector('#backup').click());
    await until('backup',()=>fs.existsSync(file)&&fs.statSync(file).size&&!fs.readdirSync(profile).some(f=>f.endsWith('.part')));
    const value=JSON.parse(fs.readFileSync(file));
    fs.unlinkSync(file);
    return value;
  };
  let first;
  for(let i=0;i<2;i++){
    url=`http://${address}/session`;
    const session=await request('',{capabilities:{alwaysMatch:{browserName:'firefox',
      'moz:firefoxOptions':{binary:process.env.FIREFOX,args:['-profile',profile],prefs:{
        'browser.download.folderList':2,'browser.download.dir':profile,
        'browser.download.useDownloadDir':true,'browser.download.alwaysOpenPanel':false,
        'browser.helperApps.neverAsk.saveToDisk':'application/json',
      }}}}});
    url+='/'+session.sessionId;
    assert.equal(session.capabilities['moz:profile'],profile);
    try{
      if(process.env.PREPARE55){
        const {prepare}=await import('./cross55.mjs');
        first=await prepare(run,route=>request('/url',{url:server.root+'/customizer/'+route}),
          ()=>request('/window/rect',{width:390,height:844}),async name=>{
            await run(()=>document.querySelector('#copy-4').focus());
            const value={ArrowUp:'\uE013',ArrowRight:'\uE014'}[name];
            await request('/actions',{actions:[{type:'key',id:'keys',actions:[{type:'keyDown',value},{type:'keyUp',value}]}]});
          },async()=>{
            const file=profile+'/plate.3mf';
            await run(()=>document.querySelector('#export-plate').click());
            await until('plate',()=>fs.existsSync(file)&&fs.statSync(file).size&&!fs.readdirSync(profile).some(f=>f.endsWith('.part')));
            return file;
          },first);
        if(i)console.log('Firefox',session.capabilities.browserVersion);
        continue;
      }
      await open(i?'':process.env.GRID5?'?model=gridfinity-layout':'?model=modular-subrack');
      if(!i){
        await run(()=>{window.confirm=()=>true;window.prompt=(_,v)=>v;});
        await click('New local project');await status('Saved locally');
        await click('Duplicate document');await status('Saved locally');
        first=await download();
        if(process.env.GRID5){
          assert.equal(first.documents[0].design.model,'gridfinity-layout');
          await run(()=>document.querySelector('#cell-0-1').click());
          await click('Height +');await status('Saved locally');
          first=await download();
          assert.equal(first.documents[1].design.parameters.bins[2].bin.height,4);
        }
        assert.equal(first.documents.length,2);
        assert.equal(first.active,first.documents[1].id);
      }else{
        await status('Saved locally');
        assert.deepEqual(await download(),first);
        const old=await request('/window',undefined,'GET');
        const {handle}=await request('/window/new',{type:'tab'});
        await request('/window',{handle});
        await open('');await status('Saved locally');
        await click('Move first');await status('Saved locally');
        const winner=await download();
        assert.deepEqual(winner.documents,[...first.documents].reverse());
        await request('/window',{handle:old});
        await run(()=>document.querySelector('[data-document]').click());
        await status('Conflict');
        const rescue=await download();
        assert.equal(rescue.active,first.documents[0].id);
        await request('/window',{handle});
        await open('');await status('Saved locally');
        assert.deepEqual(await download(),winner);
        console.log('Firefox',session.capabilities.browserVersion,'restart, stale writer, rescue and winning backup passed');
      }
    }finally{await request('',undefined,'DELETE');}
  }
}finally{
  driver.kill();
  server.close();
  fs.rmSync(profile,{recursive:true,force:true});
}
