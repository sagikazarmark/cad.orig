// Trusted synthetic fixtures. Only aggregate observations go into the evidence tree.
import {chromium} from 'playwright';
import {args,serve,diagnostics} from './browser05.mjs';
import {observe,hit,pathFor} from './gestures3.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';

const root=resolve(process.env.RESULTS||fs.mkdtempSync('out/project45-'));
fs.mkdirSync(root,{recursive:true});
const mode=process.argv[2]||'smoke';
const server=await serve(process.argv[3]||'dist');
const cad=resolve(process.env.CARGO_TARGET_DIR||'target','release/cad');
const cli=(...a)=>JSON.parse(execFileSync(cad,['project',...a,'--json']));
const read=f=>JSON.parse(fs.readFileSync(f));
const write=(name,v)=>fs.writeFileSync(`${root}/${name}.json`,JSON.stringify(v,null,2)+'\n');
const file=(name,v)=>({name:name+'.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(v))});
const same=(a,b)=>{const logical=({id,...rest})=>rest;assert.deepEqual(logical(a),logical(b));};
const errors=[],answers=[];
let context,p;
const button=name=>p.getByRole('button',{name,exact:true});
const click=name=>button(name).click();
const status=text=>p.waitForFunction(t=>document.querySelector('#save-status')?.textContent.includes(t),text);
const saved=()=>status('Saved locally');
const ready=()=>p.waitForFunction(()=>probe.engine()?.can_export && probe.frames()[0]?.revision===probe.engine().revision);
async function openAttached(){
  const before=await p.evaluate(()=>probe.engine().revision);
  const fixture='examples/attached.json';
  await p.setInputFiles('#import',fixture);
  // Opening clears the previous job until the replacement preview arrives.
  await p.waitForFunction(previous=>{
    const e=probe.engine();
    return e?.can_export && e.accepted===previous+1 && e.revision===e.accepted &&
      e.manifest?.configuration.parameters.instances[1].attachment &&
      probe.frames()[0]?.revision===e.accepted;
  },before);
  assert.deepEqual(await p.evaluate(()=>probe.engine().manifest.configuration),read(fixture));
}
const open=async()=>{if(!await p.locator('#library').count())await p.click('#projects');};
const close=async()=>{if(await p.locator('#library').count())await p.click('#close-projects');};
const docs=()=>p.locator('[data-document]').evaluateAll(nodes=>nodes.map(n=>n.dataset.document));
const activate=async id=>{
  await open();
  await p.click(`[data-document="${id}"]`);
  await saved();
  await ready();
};
async function download(id,name){
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#'+id)]);
  await dl.saveAs(`${root}/${name}`);
}
async function backup(name='backup'){
  await open();
  await download('backup',name+'.json');
  return read(`${root}/${name}.json`);
}
async function load(path,local=true){
  await open();
  await p.getByLabel(local?'Import project':'Open in session',{exact:true}).setInputFiles(path);
}
async function page(route='?debug'){
  p=await context.newPage();
  p.setDefaultTimeout(15000);
  p.on('dialog',d=>d.accept(d.type()==='prompt'?answers.shift():undefined));
  p.on('pageerror',e=>{errors.push(e.name);console.error(e.message.slice(0,200));});
  p.on('console',m=>{if(m.type()==='error')errors.push(m.text().slice(0,200));});
  await p.goto(server.root+(mode==='baseline' || (mode==='bench' && process.env.M45_CONTROL==='base') ? '/studio/' : '/customizer/')+route);
  await p.locator(mode==='baseline'?'#save':'#projects').waitFor();
  return p;
}
async function launch(profile,route){
  if(context)await context.close();
  context=await chromium.launchPersistentContext(`${root}/${profile}`,{
    executablePath:process.env.CHROME,args,viewport:{width:1440,height:960}
  });
  await context.addInitScript(observe);
  await context.addInitScript(()=>{
    Object.defineProperty(navigator,'gpu',{value:undefined});
    const put=IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put=function(...a){
      if(window.fault==='quota')throw new DOMException('test','QuotaExceededError');
      const request=put.apply(this,a);
      if(window.fault==='abort'&&a[1]==='last')this.transaction.abort();
      return request;
    };
    const complete=Object.getOwnPropertyDescriptor(IDBTransaction.prototype,'oncomplete');
    Object.defineProperty(IDBTransaction.prototype,'oncomplete',{...complete,set(fn){
      const hold=window.hold===this.mode;
      return complete.set.call(this,hold?()=>{window.resume=fn;}:fn);
    }});
    window.Worker=class extends Worker{
      constructor(...args){
        super(...args);
        this.addEventListener('message',e=>{
          if(!window.late||JSON.parse(e.data.meta||'{}').kind!=='preview')return;
          e.stopImmediatePropagation();
          window.late=false;
          window.reply=()=>this.dispatchEvent(new MessageEvent('message',{data:e.data}));
        },true);
      }
    };
  });
  await page(route);
}
async function fit(c,n,b){
  await close();
  for(const [id,value] of Object.entries({channel_dmm:c,nut_dmm:n,bore_dmm:b}))
    await p.selectOption('#'+id,String(value));
  await p.click('#rack-apply');
  await saved();
  await ready();
}
async function create(){
  await ready();
  await open();
  answers.push('Rack experiments','Nominal');
  await click('New local project');
  await saved();
  await ready();
}
async function duplicate(name){
  await open();answers.push(name);await click('Duplicate document');await saved();
}
async function record(id){
  return p.evaluate(id=>new Promise((resolve,reject)=>{
    const req=indexedDB.open('part-studio');
    req.onsuccess=()=>{
      const db=req.result;
      const read=db.transaction('projects').objectStore('projects').get(id);
      read.onsuccess=()=>{db.close();resolve(read.result);};
      read.onerror=reject;
    };
  }),id);
}
function fixture(){
  const d=read('examples/reference.json');
  const asset=d.parameters.definitions.find(d=>d.component.model==='step-reference').component.parameters;
  asset.step=fs.readFileSync(`${root}/drilled.step`,'ascii');
  asset.sha256=createHash('sha256').update(asset.step).digest('hex');
  write('embedded',d);
  return d;
}
async function story(){
  await launch('first','?model=modular-subrack&debug');
  await create();
  const [nominal]=await docs();
  await duplicate('Tight');
  await fit(27,57,34);
  await activate(nominal);
  await duplicate('Loose');
  await fit(29,61,38);
  await open();
  const [,tight,loose]=await docs();
  await p.click(`[data-compare="${tight}"]`);
  const diff=await p.innerText('#comparison');
  for(const value of ['2.7 → 2.9 mm','5.7 → 6.1 mm','3.4 → 3.8 mm'])assert(diff.includes(value));
  await p.screenshot({path:`${root}/compare.png`});
  await close();
  await p.waitForFunction(()=>document.activeElement?.id==='projects');
  await p.click('#fork');await saved();await ready();
  await p.fill('input[name=x]','5');await click('Apply');await saved();await ready();
  const first=await backup('moved');
  const fork=first.active;
  assert.equal(first.documents[3].design.parameters.instances[0].translation[0],5);
  assert.equal(first.documents[3].origin.source,loose);
  await click('Open current source · Loose');
  await saved();await ready();
  await activate(fork);
  await close();assert.equal(await p.inputValue('input[name=x]'),'5');
  assert(await button('Undo').isDisabled());
  await activate(loose);
  await close();
  await p.fill('#provenance','Independent study');
  await p.click('#rack-apply');await saved();await ready();
  await activate(fork);
  const before=await backup('before');
  assert.deepEqual(before.documents[3],first.documents[3]);
  assert.equal(before.documents[2].design.parameters.fit.provenance,'Independent study');
  assert.deepEqual(before.documents[0].design,read('examples/subrack.json'));
  await launch('first');
  await saved();await ready();
  const reopened=await backup('portable');
  assert.deepEqual(reopened,before);
  assert.equal(reopened.active,fork);
  assert.equal(cli('list',`${root}/portable.json`).count,4);
  await close();
  await p.click('#theme');
  await p.setViewportSize({width:360,height:800});
  await open();
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=360));
  await p.screenshot({path:`${root}/narrow.png`});
  await launch('second','?model=washer&debug');
  await load(`${root}/portable.json`);await saved();await ready();
  const imported=await backup('imported');
  same(imported,before);assert.notEqual(imported.id,before.id);
  await close();
  await download('bundle','fork.zip');
  await ready();
  await activate(nominal);await close();
  await click('Fit coupon');await saved();await ready();
  await download('bundle','coupon.zip');await ready();
  await download('prototype','prototype.zip');await ready();
  const project=await backup('reimported');
  assert.equal(project.documents[0].design.parameters.coupon,true);
  assert.equal(cli('validate',`${root}/reimported.json`).count,4);
  console.log('Restart, independent variants, reimport and downloads passed');
  await activate(tight);await click('Fork assembly');await saved();await ready();
  const second=(await docs())[4];
  await activate(fork);await p.click('#open-source');await saved();
  await click('Trash document');await saved();
  await activate(fork);
  assert((await p.innerText('#library')).includes('Source unavailable'));
  await p.getByRole('button',{name:/^Restore Loose/}).click();await saved();
  await activate(second);await p.click('#open-source');await saved();
  assert.equal((await backup()).active,tight);
  await duplicate('Tight');await ready();await close();
  await p.fill('#bay-label','Scratch');await p.click('#rack-apply');await click('Undo');await saved();
  assert.deepEqual((await backup()).documents[5].design,first.documents[1].design);
  await p.setInputFiles('#import','examples/mount.json');await p.locator('[data-document]').nth(6).waitFor();await saved();
  await p.setInputFiles('#import',file('embedded',fixture()));await p.locator('[data-document]').nth(7).waitFor();await saved();
  await activate(nominal);
  const mixed=await backup('mixed');
  assert.equal(mixed.documents[6].design.model_version,2);
  assert.deepEqual(mixed.documents[7].design,read(`${root}/embedded.json`));
  await close();await download('prototype','private-check.zip');await ready();
  await open();await click('Remove local project and recovery');await status('Session only');
  assert.equal(await record(imported.id),undefined);
  await load(`${root}/portable.json`);await saved();
  const copy=await backup();
  await load(`${root}/portable.json`);
  await p.waitForFunction(()=>document.querySelectorAll('#library button').length>0 &&
    [...document.querySelectorAll('#library button')].filter(n=>n.textContent.startsWith('Open Rack experiments')).length===2);
  await saved();
  assert.notEqual((await backup()).id,copy.id);
  await launch('third','?model=washer&debug');
  cli('pack','examples/subrack.json','examples/mount.json',`${root}/embedded.json`,'--out',`${root}/from-native`);
  const native=`${root}/from-native/project.cadproject.json`;
  await load(native);await saved();
  const round=await backup('native-round');
  same(round,read(native));
  assert.equal(cli('validate',`${root}/native-round.json`).count,3);
  cli('pack','examples/subrack-coupon.json',`${root}/embedded.json`,'--out',`${root}/privacy`);
  const pair=`${root}/privacy/project.cadproject.json`;
  await load(pair);
  await p.waitForFunction(()=>document.querySelectorAll('[data-document]').length===2);
  await saved();await ready();
  same(await backup('pair'),read(pair));
  await close();await download('prototype','pair.zip');await ready();
  await download('export','pair.step');await ready();
  await download('bundle','pair-source.zip');await ready();
  console.log('Multiple forks, trash, undo, mixed models and native round trip passed');
}

async function failures(){
  await launch('races','?model=modular-subrack&debug');
  await create();
  await duplicate('Other');
  await fit(27,57,34);
  await open();
  const [a,b]=await docs();
  const start=await backup('start');
  // Opening the launcher while startup enumeration is pending must refresh
  // its list without cancelling restoration of the active project.
  await p.addInitScript(()=>{if(location.search.includes('holdList'))window.hold='readonly';});
  await p.goto(server.root+'/customizer/?debug&holdList');
  await p.waitForFunction(()=>window.resume);
  await p.evaluate(()=>{window.hold=null;});
  await open();
  await button('Previous save').waitFor();
  await p.evaluate(()=>window.resume());
  await saved();await ready();
  assert.deepEqual(await backup(),start);
  await close();
  await p.fill('#bay-slot','5.');
  await p.dispatchEvent('#bay-slot','keydown',{key:'Escape',isComposing:true});
  assert.equal(await p.inputValue('#bay-slot'),'5.');
  await open();
  await p.click(`[data-document="${a}"]`);
  assert.deepEqual(await backup(),start);
  await close();await p.press('#bay-slot','Escape');
  await ready();
  // Hold a save acknowledgement and one actual build during A -> B -> A.
  await activate(a);
  await p.evaluate(()=>{window.hold='readwrite';window.late=true;});
  await p.click(`[data-document="${b}"]`);
  await p.waitForFunction(()=>window.resume&&window.reply);
  await p.click(`[data-document="${a}"]`);
  assert(await p.isDisabled('#export'));
  await click('Trash document');
  assert(await p.isDisabled('#export'));
  await status('Saving');
  await close();
  await p.selectOption('#channel_dmm','29');await p.click('#rack-apply');
  assert(await p.isDisabled('#export'));
  const pending=await backup('pending');
  assert.equal(pending.active,b);
  assert.equal(pending.documents.find(d=>d.id===b).design.parameters.fit.channel_dmm,29);
  assert(pending.documents[0].trashed);
  await status('Saving');
  assert.notDeepEqual(JSON.parse((await record(start.id)).body),pending);
  await p.evaluate(()=>{window.hold=null;window.resume();window.reply();});
  await saved();await ready();
  const after=await backup('late');
  assert.deepEqual(after,pending);
  assert.equal(after.active,b);
  assert.equal(await p.inputValue('#channel_dmm'),'29');
  assert.equal(await p.evaluate(()=>probe.engine().manifest.configuration.parameters.fit.channel_dmm),29);
  assert(after.documents[0].trashed);
  assert.deepEqual(JSON.parse((await record(start.id)).body),after);
  assert.deepEqual(await p.evaluate(()=>probe.violations),[]);
  await p.getByRole('button',{name:/^Restore Nominal/}).click();await saved();
  await activate(a);
  // Delayed read cannot replace a later selection.
  await p.evaluate(()=>{window.resume=null;window.hold='readonly';});
  await click('Reload saved');await p.waitForFunction(()=>window.resume);
  await p.evaluate(()=>{window.hold=null;});
  await p.click(`[data-document="${b}"]`);await saved();
  await p.evaluate(async()=>{window.resume();await probe.settle();});
  assert.equal((await backup()).active,b);
  const old=await record(start.id);
  for(const [fault,error] of [['quota','Quota exceeded'],['abort','Storage unavailable']]){
    await p.evaluate(v=>window.fault=v,fault);
    answers.push(fault);
    await click('Rename document');await click('Save now');await status(error);
    assert.deepEqual(await record(start.id),old);
    const rescue=await backup('rescue');
    assert.equal(rescue.documents[1].name,fault);
    await status(error);
  }
  await p.evaluate(()=>window.fault=null);
  await click('Reload saved');await saved();
  assert.equal((await backup()).documents[1].name,'Other');
  // Terminate only our disposable browser after an acknowledged save and an
  // aborted edit. Verify ownership against its unique user-data directory.
  await p.evaluate(()=>window.fault='abort');
  answers.push('Interrupted');await click('Rename document');await status('Storage unavailable');
  const client=await context.browser().newBrowserCDPSession();
  const {processInfo}=await client.send('SystemInfo.getProcessInfo');
  const {id:pid}=processInfo.find(row=>row.type==='browser');
  assert(fs.readFileSync(`/proc/${pid}/cmdline`,'utf8').replaceAll('\0',' ')
    .includes(` --user-data-dir=${root}/races `));
  const closed=context.waitForEvent('close');
  process.kill(pid,'SIGKILL');
  await closed;
  context=null;
  await launch('races');await saved();await open();
  assert.equal((await backup()).documents[1].name,'Other');
  const good=await record(start.id);
  for(const [input,msg] of [[file('future',{...start,project_version:6}),'/project_version'],
    [file('bad',{}),'Invalid project JSON'],
    [{name:'big.json',mimeType:'application/json',buffer:Buffer.alloc(9*1048576+1)},'exceeds']]){
    await load(input);await p.locator('#library').getByText(msg,{exact:false}).first().waitFor();
    assert.deepEqual(await record(start.id),good);
  }
  const one=p;
  const two=await page();await saved();await open();
  answers.push('Winner');await click('Rename project');await saved();
  p=one;
  answers.push('Loser');await click('Rename project');await status('Conflict');
  assert.equal(JSON.parse((await record(start.id)).body).name,'Winner');
  await click('Save as copy');await saved();
  const other=await backup('copy');
  assert.notEqual(other.id,start.id);assert.equal(other.name,'Loser');
  p=two;await click('Previous save');await status('Session only');
  const recovered=await backup('previous');
  same(recovered,JSON.parse(good.body));
  await launch('races','?model=washer&debug');
  await ready();assert.equal(await p.locator('#save-status').textContent(),'Session only');
  assert.equal(JSON.parse((await record(start.id)).body).name,'Winner');
  // Corrupt current body. Never silently adopt previous.
  await p.evaluate(id=>new Promise(resolve=>{
    const req=indexedDB.open('part-studio');
    req.onsuccess=()=>{
      const db=req.result,tx=db.transaction(['projects','index'],'readwrite');
      const store=tx.objectStore('projects'),get=store.get(id);
      get.onsuccess=()=>store.put({...get.result,body:'{'},id);
      tx.objectStore('index').put({last:id},'last');
      tx.oncomplete=()=>{db.close();resolve();};
    };
  }),start.id);
  await p.goto(server.root+'/customizer/?debug');
  await p.getByText(/Invalid project JSON/).waitFor();
  assert.equal((await record(start.id)).body,'{');
  await p.locator('#library div').filter({hasText:/Open Winner/}).last().getByRole('button',{name:'Previous save'}).click();
  await p.getByText(/Recovery ·/).waitFor();
  same(await backup(),JSON.parse(good.body));
  await p.addInitScript(()=>Object.defineProperty(window,'indexedDB',{get(){throw new Error('test');}}));
  await p.reload();await open();await p.getByText(/Storage unavailable/).first().waitFor();
  await load('examples/rack.cadproject.json',false);
  await p.locator('[data-document]').nth(3).waitFor();
  same(await backup(),read('examples/rack.cadproject.json'));
  await launch('rejected','?model=assembly&debug');
  await ready();
  await openAttached();
  await create();await close();
  execFileSync(cad,['generate','examples/attached.json','--format','step','--out',`${root}/multi`]);
  await p.setInputFiles('#reference',`${root}/multi/assembly.step`);
  await p.waitForFunction(()=>probe.engine().failure==='Modeling');
  await saved();assert(await p.isDisabled('#export'));
  const rejected=await backup('rejected');
  assert(rejected.documents[0].design.parameters.definitions.some(d=>d.component.model==='step-reference'));
  await p.reload();await saved();
  await p.waitForFunction(()=>probe.engine().failure==='Modeling');
  assert.deepEqual(await backup(),rejected);
  await click('Previous save');await status('Session only');await ready();
  // A stale tab editing after explicit deletion cannot recreate the key.
  await launch('deletion','?model=modular-subrack&debug');
  await create();
  const live=(await backup()).id;
  const deleting=p;
  const stale=await page();await saved();
  p=deleting;await click('Remove local project and recovery');await status('Session only');
  p=stale;
  await p.fill('#bay-label','After delete');await p.click('#rack-apply');
  await p.keyboard.press('Control+s');await status('Conflict');
  assert.equal(await record(live),undefined);
  assert.equal((await backup()).documents[0].design.parameters.bays[0].label,'After delete');
  await launch('typing','?model=washer&debug');
  await create();await close();
  await p.fill('input[name="/bore"]','5.8');await status('Unsaved');
  await p.keyboard.press('Control+s');await saved();
  await p.fill('input[name="/bore"]','11');await status('unfinished draft');
  const valid=await backup('valid');
  assert.equal(valid.documents[0].design.parameters.bore,5.8);
  await p.reload();await saved();await ready();
  assert.equal(await p.inputValue('input[name="/bore"]'),'5.8');
  await launch('motion','?model=assembly&debug');
  await ready();
  await openAttached();
  await create();
  const project=(await backup('motion-start')).id;
  await close();await p.click('#handles');await p.click('#snap');
  await p.locator('#snap[aria-pressed=true]').waitFor();
  const before=await record(project);
  const frame=await p.evaluate(async()=>{
    await probe.settle();probe.traffic.length=0;return probe.frames()[0];
  });
  const box=await p.evaluate(hit,'tx');
  // A change in the canvas rectangle cancels manipulation in the viewport.
  // Record the transient layout too: after cancellation it can be identical
  // to the initial layout, with export once again valid for the saved pose.
  await p.evaluate(()=>{
    probe.motion=[];
    const snapshot=()=>{
      const {x,y,width,height}=document.querySelector('canvas').getBoundingClientRect();
      const sample={x,y,width,height,header:document.querySelector('header').offsetHeight,
        trial:!!probe.trial(),exportDisabled:document.querySelector('#export').disabled};
      const last=probe.motion.at(-1);
      if(!last||Object.keys(sample).some(k=>last[k]!==sample[k]))probe.motion.push(sample);
    };
    probe.motionObserver=new MutationObserver(snapshot);
    probe.motionObserver.observe(document.body,{subtree:true,attributes:true,childList:true});
    snapshot();
  });
  await p.mouse.move(box.x,box.y);await p.mouse.down();
  for(const [x,y] of pathFor(box,frame.bounds,{},0,false,false,10,20))await p.mouse.move(x,y);
  await p.evaluate(()=>probe.settle());
  const motion=await p.evaluate(()=>{
    probe.motionObserver.disconnect();
    return {layout:probe.motion,captured:probe.owner?.hasPointerCapture(probe.trace?.id),
      trial:probe.trial()?.dataset.trial,canExport:probe.engine().can_export};
  });
  console.log('Project drag',JSON.stringify(motion));
  assert(await p.isDisabled('#export'));
  assert.equal(motion.trial,'true');
  assert.equal(motion.captured,true);
  assert.equal(motion.canExport,false);
  assert.deepEqual(await p.evaluate(()=>probe.traffic),[]);
  assert.deepEqual(await record(project),before);
  await p.mouse.up();await saved();await ready();
  const moved=await record(project);
  assert.equal(moved.revision,before.revision+1);
  assert.equal(JSON.parse(moved.body).documents[0].design.parameters.instances[0].translation[0],10);
  const counters=await p.evaluate(()=>[probe.traffic.length,probe.engine().manifest.cache.solid_builds,
    probe.frames()[0].total.geometry.uploads]);
  assert.deepEqual(counters,[1,0,frame.total.geometry.uploads]);
  console.log('Schemaform draft isolation and 20 held pointer moves, one accepted release passed');
  console.log('Late work, IME, conflict, damaged records, rollback, quota and session rescue passed');
}

async function soak(){
  await launch('soak','?model=modular-subrack&debug');
  await create();await duplicate('Twin');await ready();
  const [a,b]=await docs();
  await activate(a);
  const original=await backup();
  const cdp=await context.newCDPSession(p);
  const samples=[];
  for(let i=1;i<=1000;i++){
    // Each group returns to nominal on A with empty history.
    await p.evaluate(async ({i,a,b})=>{
      const wait=async f=>{
        const start=performance.now();
        while(!f()){if(performance.now()-start>12000)throw Error(`settling ${i} ${probe.engine().revision} ${document.querySelector('#save-status').textContent}`);await new Promise(requestAnimationFrame);}
      };
      const prev=probe.engine().revision;
      const phase=i%10;
      const switchTo=phase===5?b:phase===0?a:null;
      if(switchTo)document.querySelector(`[data-document="${switchTo}"]`).click();
      else{
        document.querySelector('[data-bay=b]').click();
        await wait(()=>document.querySelector('[data-bay=b]').ariaPressed==='true');
        const name=[1,3,6,8].includes(phase)?'+5 mm':'−5 mm';
        [...document.querySelectorAll('#rack button')].find(el=>el.textContent===name).click();
      }
      await wait(()=>probe.engine().revision>prev);
      document.querySelector('#save-now').click();
      await wait(()=>probe.engine().can_export && probe.frames()[0]?.revision===prev+1 &&
        document.querySelector('#save-status').textContent==='Saved locally');
      if(probe.traffic.splice(0).filter(t=>t.kind==='build'&&t.revision>prev).length!==1 ||
          probe.engine().manifest.cache.solid_builds || probe.violations.length)throw Error('unexpected geometry');
    },{i,a,b});
    if(i%100)continue;
    await p.evaluate(()=>probe.settle());
    await cdp.send('HeapProfiler.collectGarbage');
    const row=await p.evaluate(async()=>{
      const m=await import('/customizer/customizer.js');
      return {live:m.live_bytes(),blocks:m.live_count(),undo:+document.querySelector('#rack').dataset.undo,
        frames:probe.frames().length,uploads:probe.frames()[0].total.geometry.uploads,worker:probe.engine().capacity};
    });
    const raw=await record(original.id);
    const project=JSON.parse(raw.body);
    const usage=await cdp.send('Storage.getUsageAndQuota',{origin:server.root});
    samples.push({i,...row,stored:Buffer.byteLength(JSON.stringify(raw)),
      db:usage.usageBreakdown.find(v=>v.storageType==='indexeddb')?.usage,
      heap:(await cdp.send('Runtime.getHeapUsage')).usedSize,dom:await cdp.send('Memory.getDOMCounters')});
    write('soak',samples);
    if(i%10===0){
      assert.equal(project.active,a);assert.equal(row.undo,0);
      for(const d of project.documents)assert.deepEqual(d.design,original.documents[0].design);
    }
    assert.equal(row.frames,1);
  }
  console.log('Mixed actions completed',samples.at(-1));
  const end=await backup('end');
  const cycles=[];
  for(let i=0;i<3;i++){
    await launch('soak');
    await saved();await ready();
    assert.deepEqual(await backup('restart'),end);
    const client=await context.newCDPSession(p);
    const quota=await client.send('Storage.getUsageAndQuota',{origin:server.root});
    cycles.push(quota.usageBreakdown.find(v=>v.storageType==='indexeddb').usage);
  }
  await click('Trash document');await saved();
  const reduced=await backup('reduced');
  assert.equal(reduced.documents.filter(d=>!d.trashed).length,1);
  await click('Remove local project and recovery');await status('Session only');
  assert.equal(await record(original.id),undefined);
  await launch('soak');await ready();
  assert.equal(await p.locator('#save-status').textContent(),'Session only');
  write('restart',{db:cycles,remaining:0});
}

async function benchmark(baseline){
  const result={cpu:os.cpus()[0].model,platform:os.platform(),args};
  for(const size of ['small','heavy']){
    await launch(`${mode}-${size}`,'?model=modular-subrack&debug');
    await ready();
    result.browser=context.browser()?.version()||await p.evaluate(()=>navigator.userAgent);
    result.display=await diagnostics(p);
    const samples=result[size]=[];
    // Same rack Apply to matching frame on both distributions. No persistence
    // in the baseline. Candidate samples below include a local project.
    const apply=async i=>p.evaluate(async i=>{
      const el=s=>document.querySelector(s);
      const wait=f=>new Promise((resolve,reject)=>{
        const done=()=>{if(f()){observer.disconnect();clearTimeout(timer);resolve(performance.now());}};
        const timer=setTimeout(()=>{observer.disconnect();reject(Error('timed out'));},10000);
        const observer=new MutationObserver(done);
        observer.observe(document.querySelector('main'),{subtree:true,attributes:true,childList:true,characterData:true});
        done();
      });
      const before=probe.engine().revision;
      const input=el('#bay-label');
      input.value=`Bay ${i}`;
      input.dispatchEvent(new Event('input',{bubbles:true}));
      await wait(()=>!el('#rack-apply').disabled);
      const start=performance.now();
      el('#rack-apply').click();
      const painted=wait(()=>probe.engine().can_export && probe.frames()[0]?.revision===before+1);
      if(!el('#save-status') || el('#save-status').textContent==='Session only')return {apply_ms:(await painted)-start};
      const [built,ack]=await Promise.all([painted,wait(()=>el('#save-status').textContent==='Saved locally'&&probe.engine().revision>before)]);
      return {apply_ms:built-start,ack_ms:ack-start};
    },i);
    if(baseline){
      // Standalone Save JSON ends at download dispatch.
      if(size==='heavy'){
        await p.setInputFiles('#import',file('embedded',fixture()));
        await p.locator('#source-save').waitFor();
        await ready();
      }
      await p.evaluate(()=>{
        document.querySelector('#save').addEventListener('click',()=>window.begin=performance.now(),true);
        HTMLAnchorElement.prototype.click=function(){
          const download_ms=performance.now()-window.begin;
          const bytes=new TextEncoder().encode(decodeURIComponent(this.href.split(',')[1])).length;
          window.sample={download_ms,bytes};
        };
      });
      for(let i=0;i<20;i++){
        const build=size==='small'?await apply(i):{};
        await p.click('#save');
        const row=await p.evaluate(()=>{const r=window.sample;window.sample=null;return r;});
        assert(row.bytes>0);
        samples.push({...row,...build});
      }
      continue;
    }
    const files=['examples/subrack.json','examples/subrack.json'];
    if(size==='heavy'){fixture();files.push(...Array(4).fill(`${root}/embedded.json`));}
    cli('pack',...files,'--out',`${root}/case-${size}`);
    await load(`${root}/case-${size}/project.cadproject.json`);await saved();await ready();
    const [a,b]=await docs();
    const initial=await backup('timing');
    const cdp=await context.newCDPSession(p);
    for(let i=0;i<20;i++){
      const build=await apply(i);
      const sample=await p.evaluate(async ({i,a,b})=>{
        const el=s=>document.querySelector(s);
        const wait=f=>new Promise((resolve,reject)=>{
          const done=()=>{if(f()){observer.disconnect();clearTimeout(timer);resolve(performance.now());}};
          const timer=setTimeout(()=>{observer.disconnect();reject(Error('timed out'));},10000);
          const observer=new MutationObserver(done);
          observer.observe(document.querySelector('main'),{subtree:true,attributes:true,childList:true,characterData:true});
          done();
        });
        const before=probe.engine().revision;
        const saved=()=>el('#save-status').textContent==='Saved locally';
        const next=i%2?a:b;
        const mark=performance.now();
        el(`[data-document="${next}"]`).click();
        const changed=await wait(()=>el(`[data-document="${next}"]`).ariaPressed==='true');
        // A newly mounted viewport exposes an empty data-frame until its first draw.
        const built=await wait(()=>probe.engine().can_export&&probe.frames()[0]?.revision===before+1);
        await wait(saved);
        if(probe.traffic.splice(0).filter(t=>t.kind==='build'&&t.revision>=before).length!==2
          ||probe.engine().manifest.cache.solid_builds)throw Error('unexpected builds');
        return {switch_ms:changed-mark,rebuild_ms:built-changed};
      },{i,a,b});
      const current=await backup('timing');
      const raw=await record(initial.id);
      assert.deepEqual(JSON.parse(raw.body),current);
      sample.backup=fs.statSync(`${root}/timing.json`).size;
      sample.stored=Buffer.byteLength(JSON.stringify(raw));
      sample.db=(await cdp.send('Storage.getUsageAndQuota',{origin:server.root})).usageBreakdown.find(v=>v.storageType==='indexeddb').usage;
      sample.recovery_ms=await p.evaluate(()=>new Promise(resolve=>{
        const start=performance.now();
        const observer=new MutationObserver(()=>{
          if(document.querySelector('#save-status').textContent==='Session only'){
            observer.disconnect();resolve(performance.now()-start);
          }
        });
        observer.observe(document.querySelector('#save-status'),{childList:true,characterData:true,subtree:true});
        [...document.querySelectorAll('#library button')].find(b=>b.textContent==='Previous save').click();
      }));
      await ready();
      same(await backup('timing'),JSON.parse(raw.previous));
      await p.getByRole('button',{name:/^Open Project ·/}).click();
      await saved();await ready();
      samples.push({...build,...sample});
      write('timings',result);
    }
  }
  write(baseline?'baseline':'timings',result);
}

try{
  console.log(mode,root);
  if(mode==='smoke'){await story();await failures();}
  else if(mode==='failures')await failures();
  else if(mode==='soak')await soak();
  else if(['baseline','bench'].includes(mode))await benchmark(mode==='baseline');
  else throw Error('Unknown mode');
  assert.deepEqual(errors,[]);
}finally{
  await context?.close();
  server.close();
}
