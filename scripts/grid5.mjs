// Trusted local fixtures only. Every invocation creates a disposable profile.
import {chromium} from 'playwright';
import {serve,args,diagnostics} from './browser05.mjs';
import {observe} from './gestures3.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';

fs.mkdirSync('out',{recursive:true});
const mode=process.argv[2]||'tour', root=resolve(process.env.RESULTS||fs.mkdtempSync('out/grid5-'));
fs.mkdirSync(root,{recursive:true});
const profile=fs.mkdtempSync(`${root}/profile-`), dist=resolve(process.argv[3]||'dist');
const server=await serve(dist,{'Cache-Control':'no-store'});
const errors=[],samples=[],names=[];
let context,p;
const button=name=>p.getByRole('button',{name,exact:true});
const click=name=>button(name).click();
const engine=()=>p.evaluate(()=>probe.engine());
const ready=()=>p.waitForFunction(()=>probe.engine()?.can_export && probe.frames()[0]?.revision===probe.engine().accepted);
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
const open=async()=>{if(!await p.locator('#library').count())await p.click('#projects');};
const close=async()=>{if(await p.locator('#library').count())await p.click('#close-projects');};
const read=path=>JSON.parse(fs.readFileSync(path));
const write=()=>fs.writeFileSync(`${root}/grid-${mode}.json`,JSON.stringify(samples,null,1)+'\n');
async function start(route='?debug',base=false,restart=true){
  if(restart){
    if(context)await context.close();
    context=await chromium.launchPersistentContext(profile,{executablePath:process.env.CHROME,args,
      viewport:{width:1440,height:960}});
    await context.addInitScript(observe);
    await context.addInitScript(()=>{
      Object.defineProperty(navigator,'gpu',{value:undefined});
      window.Worker=class extends Worker{
        constructor(...args){
          super(...args);
          this.addEventListener('message',e=>{
            if(!window.holdPreview||JSON.parse(e.data.meta||'{}').kind!=='preview')return;
            e.stopImmediatePropagation();
            window.holdPreview=false;
            window.releasePreview=()=>this.dispatchEvent(new MessageEvent('message',{data:e.data}));
          },true);
        }
      };
      new MutationObserver(records=>{
        for(const {target} of records)if(target.dataset.frame){
          const f=JSON.parse(target.dataset.frame);
          if(f.revision!==probe.first?.revision)probe.first=f;
        }
      }).observe(document,{subtree:true,attributes:true,attributeFilter:['data-frame']});
      for(const type of ['click','keydown','drop'])document.addEventListener(type,()=>probe.input=performance.now(),true);
      const orig=HTMLAnchorElement.prototype.click;
      HTMLAnchorElement.prototype.click=function(){probe.anchor=performance.now();return orig.call(this);};
    });
  }
  p=await context.newPage();
  p.on('dialog',d=>d.accept(d.type()==='prompt'?names.shift():undefined));
  p.on('pageerror',e=>{errors.push(e.message);console.error(e.message.slice(0,240));});
  p.on('console',m=>{if(m.type()==='error')errors.push(m.text().slice(0,240));});
  const folder=base?resolve(process.env.M45_DIST):dist;
  // Select a matched distribution per page while sharing the origin.
  await p.route('**/*',async r=>{
    const url=new URL(r.request().url());
    if(url.origin!==server.root)return r.abort();
    const file=resolve(folder,'.'+url.pathname+(url.pathname.endsWith('/')?'index.html':''));
    if(!file.startsWith(folder+'/')||!fs.existsSync(file))return r.fulfill({status:404});
    return r.fulfill({path:file,headers:{'Cache-Control':'no-store'}});
  });
  await p.goto(server.root+(base?'/studio/':'/customizer/')+route);
  await p.locator('#projects').waitFor();
  if(mode==='rollback')assert.equal(await p.locator('#create').count(),base?0:1);
}
async function accept(action,op,warm=false){
  const [prev,uploads]=await p.evaluate(()=>[probe.engine().revision,probe.frames()[0].total.geometry.uploads]);
  await op();
  await p.waitForFunction(n=>probe.engine().failure || (probe.engine().can_export && probe.first?.revision>n),prev);
  const row=await p.evaluate(()=>{
    const e=probe.engine(), f=probe.first;
    if(e.failure)throw Error(e.status);
    const cache=e.manifest.cache;
    return {revision:e.accepted,ms:f.submitted-probe.input,dispatch:e.start-probe.input,
      worker:e.build,solid:e.timings.solid,mesh:e.timings.mesh,upload:f.uploadMs,submit:f.submitMs,
      misses:cache.mesh_misses,uploaded:f.uploaded,triangles:f.triangles,
      hits:cache.mesh_hits,builds:cache.solid_builds,uploads:f.total.geometry.uploads,
      violations:probe.violations.splice(0)};
  });
  row.uploads-=uploads;
  assert.equal(row.revision,prev+1,action);
  assert.deepEqual(row.violations,[]);
  if(warm)assert.deepEqual([row.uploads,row.builds,row.misses],[0,0,0],action);
  if(mode!=='soak')samples.push({action,...row});
}
async function download(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#'+id)]);
  if(file)await dl.saveAs(`${root}/${file}`);
  samples.push({action:id,ms:await p.evaluate(()=>probe.anchor-probe.input)});
  // A project backup is available even while an unfinished form blocks CAD.
  if(id!=='backup')await ready();
}
async function create(){
  await open();await click('New local project');
  await p.fill('#project-name','Drawer');
  await p.getByLabel('First document').fill('Original');
  await click('Save locally');
  await saved();await ready();await close();
}
async function sample(){
  const file='examples/gridfinity.cadproject.json', source=read(file);
  await start('?model=washer&debug');await ready();await open();
  await p.getByLabel('Import project',{exact:true}).setInputFiles(file);
  await saved();await ready();
  const imported=await backup();
  assert.notEqual(imported.id,source.id);
  assert.deepEqual(imported,{...source,id:imported.id});
  await close();await p.click('#cell-0-1');
  await accept('remove',()=>click('Remove'),true);
  await accept('divided copy',()=>click('Copy Four pockets · gridfinity-bin snapshot'));
  await saved();
  const copy=await backup();
  const layout=copy.documents[0].design;
  assert.deepEqual(layout.parameters.bins.at(-1).bin,source.documents[3].design.parameters);
  for(const [index,field,bad,good] of [[3,'rows',0,3],[2,'width',7,4]]){
    const doc=source.documents[index];
    await accept(doc.name,()=>p.click(`[data-document="${doc.id}"]`));
    await saved();await close();
    const input=p.locator(`input[name="/${field}"]`);
    await input.fill(String(bad));
    await p.locator('#export:disabled').waitFor();
    await p.getByText(/unfinished draft/).first().waitFor();
    assert.deepEqual((await backup()).documents[index].design,doc.design);
    await close();
    await input.fill(String(good));await ready();await saved();
    const changed=await backup();
    assert.equal(changed.documents[index].design.parameters[field],good);
    assert.deepEqual(changed.documents[0].design,layout);
  }
  await accept('restart layout',()=>p.click(`[data-document="${source.active}"]`));
  await saved();
  const final=await backup();
  await start();await saved();await ready();
  assert.deepEqual(await backup(),final);
  assert.deepEqual((await engine()).manifest.configuration,layout);
}
async function backup(){
  const file=mode==='soak'?'soak-backup.json':'backup.json';
  await open();await download('backup',file);
  return read(`${root}/${file}`);
}
async function dragBin(action,source,target,id,x){
  const before=(await engine()).manifest.configuration;
  const expected=structuredClone(before);
  expected.parameters.bins.find(bin=>bin.id===id).x=x;
  const bounds=await p.locator(target).evaluate(cell=>{
    const box=()=>cell.getBoundingClientRect().toJSON();
    window.gridDrop=null;
    cell.addEventListener('drop',event=>{
      window.gridDrop={trusted:event.isTrusted,bounds:box()};
    },{once:true,capture:true});
    return box();
  });
  await accept(action,()=>p.dragAndDrop(source,target),true);
  assert.deepEqual(await p.evaluate(()=>window.gridDrop),{trusted:true,bounds});
  assert.deepEqual((await engine()).manifest.configuration,expected);
  return before;
}
async function tour(){
  await start('?model=washer&debug');await ready();
  for(const kind of ['bin','baseplate','layout']){
    await p.click('#create');
    await accept(kind,()=>p.click(`#create-gridfinity-${kind}`));
    assert.deepEqual((await engine()).manifest.configuration,read(`examples/gridfinity-${kind}.json`));
  }
  const initial=(await engine()).manifest;
  assert.equal(initial.instances.length,5);
  assert.equal(initial.parts.length,4);
  await create();
  await p.click('#cell-0-1');
  await p.hover('#cell-1-1');
  await p.locator('#grid-editor .btn-error').first().waitFor();
  await p.focus('#cell-1-1');
  assert.equal((await engine()).can_export,true);
  await p.click('#cell-0-1');
  for(const [key,re] of [['ArrowRight',/Overlap/],['ArrowLeft',/Outside/]]){
    await p.keyboard.press(key);
    await p.getByText(re).first().waitFor();
    assert.equal((await engine()).revision,initial.revision+1);
    await p.keyboard.press('Escape');
  }
  await accept('remove',()=>click('Remove'));
  const removed=await dragBin('drag','#cell-1-1','#cell-0-1','d',0);
  assert.equal((await engine()).manifest.configuration.parameters.bins.at(-1).x,0);
  await accept('undo',()=>click('Undo'),true);
  assert.deepEqual((await engine()).manifest.configuration,removed);
  await accept('restore',()=>click('Undo'));
  assert.deepEqual((await engine()).manifest.configuration,initial.configuration);
  // Grab the eastern cell of a, move it right one space, undo the
  // entire gesture and the preceding removal independently.
  await p.click('#cell-2-0');
  await accept('remove tall',()=>click('Remove'),true);
  const removedTall=await dragBin('offset drag','#cell-1-0','#cell-2-0','a',1);
  assert.equal((await engine()).manifest.configuration.parameters.bins[0].x,1);
  await accept('undo offset',()=>click('Undo'),true);
  assert.deepEqual((await engine()).manifest.configuration,removedTall);
  assert.equal((await engine()).manifest.configuration.parameters.bins[0].x,0);
  await accept('restore tall',()=>click('Undo'),true);
  assert.deepEqual((await engine()).manifest.configuration,initial.configuration);
  for(const x of [0,1]){
    await p.click(`#cell-${x}-1`);
    await accept('free cell',()=>click('Remove'),true);
  }
  await p.click('#cell-0-0');
  await accept('turn double',()=>p.keyboard.press('r'),true);
  await accept('copy turned',()=>click('Duplicate'),true);
  const turned=(await engine()).manifest.configuration.parameters.bins;
  assert.deepEqual(turned.map(b=>[b.x,b.y,b.turns]),[[0,0,1],[2,0,0],[1,0,1]]);
  assert.notEqual(turned[0].id,turned[2].id);
  for(let i=0;i<4;i++)await accept('undo copy sequence',()=>click('Undo'),true);
  assert.deepEqual((await engine()).manifest.configuration,initial.configuration);
  await p.click('#cell-0-1');
  await p.check('#grid-editor input[type=checkbox]');
  await accept('shared divider',()=>click('Column +'));
  assert.deepEqual((await engine()).manifest.configuration.parameters.bins.map(b=>b.bin.columns),[1,1,2,2]);
  await accept('restore divider',()=>click('Undo'));
  await p.uncheck('#grid-editor input[type=checkbox]');
  await saved();await open();
  names.push('Tall');await click('Duplicate document');await saved();await ready();await close();
  await p.click('#cell-0-1');await accept('height',()=>click('Height +'));await saved();
  assert.deepEqual((await engine()).manifest.configuration.parameters.bins.map(b=>b.bin.height),[3,3,4,3]);
  await open();await p.locator('[data-compare]').first().click();
  assert.match(await p.innerText('#comparison'),/\/bins\/c\/bin\/height:/);
  const before=await backup();
  await start();await saved();await ready();
  assert.deepEqual(await backup(),before);await close();
  await accept('fork',()=>p.click('#grid-fork'),true);await saved();
  const fork=await backup();
  assert.equal(fork.documents.at(-1).design.model,'assembly');
  await close();
  const inactive=read('examples/reference.json');
  const asset=inactive.parameters.definitions.find(d=>d.component.model==='step-reference').component.parameters;
  asset.step=asset.step.replace('HEADER;','HEADER;\n').replace(/FILE_NAME\s*\(\s*'[^']*'/,"FILE_NAME('M5_PRIVATE'");
  assert(asset.step.includes('M5_PRIVATE'));
  asset.sha256=createHash('sha256').update(asset.step).digest('hex');
  await accept('reference',()=>p.setInputFiles('#import',{name:'reference.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(inactive))}));
  await saved();await open();
  await accept('original',()=>p.locator('[data-document]').first().click());await saved();
  assert(JSON.stringify(await backup()).includes('M5_PRIVATE'));
  await close();await download('bundle','worker.zip');
  await p.selectOption('#target','bin-3');
  await p.selectOption('#format','3mf');await download('export','single.3mf');
  await p.setViewportSize({width:360,height:800});await p.click('#theme');
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=360));
  await p.screenshot({path:`${root}/narrow.png`,fullPage:true});
  await start();await saved();await ready();
  assert.deepEqual((await backup()).documents[2],fork.documents[2]);
  await close();
  for(const name of ['divided','baseplate']){
    await accept('saved '+name,()=>p.setInputFiles('#import',`examples/gridfinity-${name}.json`));
    await saved();
  }
  await open();await accept('layout again',()=>p.locator('[data-document]').first().click());await close();
  await p.click('#cell-0-1');
  await accept('space',()=>click('Remove'));
  await accept('snapshot',()=>p.getByRole('button',{name:/Copy .*gridfinity-bin snapshot/}).click());
  const copied=(await engine()).manifest.configuration.parameters.bins.at(-1);
  assert.deepEqual(copied.bin,read('examples/gridfinity-divided.json').parameters);
  await accept('widen',()=>click('Width +'));
  await accept('plate snapshot',()=>p.getByRole('button',{name:/Copy .*gridfinity-baseplate snapshot/}).click());
  await accept('local edit',()=>click('Height +'));await saved();
  const edited=await backup();
  assert.deepEqual(edited.documents.at(-2).design.parameters,copied.bin);
  assert.equal(edited.documents[0].design.parameters.bins.at(-1).bin.height,4);
  assert.deepEqual(edited.documents[2],fork.documents[2]);
  // Hold a real response, undo before delivery and verify only the latest
  // recipe is exportable or persisted.
  await close();
  const prior=await engine();
  await p.evaluate(()=>{window.holdPreview=true;});
  await click('Height +');
  await p.waitForFunction(()=>window.releasePreview!==undefined);
  assert(await p.isDisabled('#export'));
  await click('Undo');
  assert(await p.isDisabled('#bundle'));
  await p.evaluate(()=>window.releasePreview());
  await ready();await saved();
  const latest=await engine();
  assert.equal(latest.accepted,prior.accepted+2);
  assert.deepEqual(latest.manifest.configuration,prior.manifest.configuration);
  assert.deepEqual((await backup()).documents[0].design,latest.manifest.configuration);
  assert.deepEqual(await p.evaluate(()=>probe.violations),[]);
}
async function rollback(){
  await start('?model=modular-subrack&debug',true);await ready();await create();
  const original=await backup();
  await start();await saved();await ready();assert.deepEqual(await backup(),original);await close();
  const m5=p;
  await start('?debug',true,false);await saved();await ready();
  const old=p;p=m5;
  await p.bringToFront();await p.click('[data-bay=b]');
  await accept('change',()=>click('+5 mm'));await saved();
  const winner=await backup();
  p=old;await p.bringToFront();await p.click('[data-bay=b]');await click('+5 mm');await p.waitForFunction(()=>document.querySelector('#save-status').textContent.includes('Conflict'));
  await start();await saved();await ready();assert.deepEqual(await backup(),winner);
  await start('?debug',true);await saved();await ready();assert.deepEqual(await backup(),winner);
  await close();await p.click('[data-bay=b]');await accept('old edit',()=>click('−5 mm'));await saved();
  const returned=await backup();
  await start();await saved();await ready();assert.deepEqual(await backup(),returned);
  // An old build must refuse a new model even when the active document is
  // familiar. Preserve both the record revision and the recovery body.
  await close();await p.click('#create');
  await accept('new model',()=>p.click('#create-gridfinity-layout'));await saved();
  await open();await accept('back to rack',()=>p.locator('[data-document]').first().click());await saved();
  const mixed=await backup();
  assert.equal(mixed.documents.at(-1).design.model,'gridfinity-layout');
  const readRecord=()=>p.evaluate(async id=>{
    const done=r=>new Promise((resolve,reject)=>{r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error);});
    const db=await done(indexedDB.open('part-studio'));
    try {return await done(db.transaction('projects').objectStore('projects').get(id));}
    finally {db.close();}
  },mixed.id);
  const expected=await readRecord();
  await start('?debug',true);
  await ready();await open();
  await p.getByText(/model\.unknown/).first().waitFor();
  assert.equal(await p.locator('[data-document]').count(),0);
  assert.deepEqual(await readRecord(),expected);
  await start();await saved();await ready();assert.deepEqual(await backup(),mixed);
}
async function bench(){
  for(let i=0;i<20;i++){
    await start('?model=washer&debug',false,!i);
    await ready();
    if(!i)fs.writeFileSync(`${root}/display.json`,JSON.stringify(await diagnostics(p),null,2)+'\n');
    await p.click('#create');
    await accept('layout',()=>p.click('#create-gridfinity-layout'));
    await p.click('#cell-0-1');
    await accept('remove',()=>click('Remove'),true);
    await p.click('#cell-1-1');
    await p.evaluate(()=>{probe.traffic.length=0;});
    await p.dispatchEvent('#cell-1-1','dragstart');
    await p.evaluate(()=>{probe.input=performance.now();document.querySelector('#cell-0-1')
      .dispatchEvent(new DragEvent('dragover',{bubbles:true,cancelable:true}));});
    await p.waitForFunction(()=>!probe.engine().can_export && probe.frames()[0].submitted>=probe.input);
    const preview=await p.evaluate(()=>({action:'preview',ms:probe.frames()[0].submitted-probe.input,
      uploads:probe.frames()[0].frame.geometry.uploads,builds:probe.traffic.length}));
    assert.equal(preview.uploads+preview.builds,0);
    samples.push(preview);
    await accept('move',()=>p.dispatchEvent('#cell-0-1','drop'),true);
    await accept('rotate',()=>click('Rotate'),true);
    await accept('undo',()=>click('Undo'),true);
    await accept('height',()=>click('Height +'));
    await accept('divider',()=>click('Column +'));
    await accept('fork',()=>p.click('#grid-fork'),true);
    await accept('return',()=>click('Return to layout'),true);
    await p.selectOption('#target','bin-3');
    await p.selectOption('#format','3mf');
    await download('export');
    write();await p.close();
  }
}
async function soak(){
  await start('?model=gridfinity-layout&debug');await ready();
  await p.click('#cell-0-1');await accept('remove',()=>click('Remove'));
  await create();await open();
  names.push('Twin');await click('Duplicate document');await saved();await ready();
  const cdp=await context.newCDPSession(p);
  const project=await backup();samples.length=0;
  for(let i=1;i<=1000;i++){
    await p.evaluate(async i=>{
      const wait=async f=>{
        const start=performance.now();
        while(!f()){if(performance.now()-start>12000)throw Error('settling '+i);await new Promise(requestAnimationFrame);}
      };
      const prev=probe.engine().revision;
      const phase=i%10;
      if(phase%5===0)document.querySelectorAll('[data-document]')[phase===5?0:1].click();
      else{
        const key=phase%5;
        if(key===1){
          document.querySelector('#cell-1-1').click();
          await wait(()=>document.querySelector('#grid-editor').textContent.includes('Selected: Bin d'));
        }
        const target=['','Move left','Rotate','Undo','Move right'][key];
        [...document.querySelectorAll('#grid-editor button')].find(el=>(el.getAttribute('aria-label')||el.textContent)===target).click();
      }
      await wait(()=>probe.engine().revision>prev);
      document.querySelector('#save-now').click();
      await wait(()=>probe.engine().can_export && probe.frames()[0]?.revision===prev+1 &&
        document.querySelector('#save-status').textContent==='Saved locally');
      if(probe.traffic.splice(0).filter(t=>t.kind==='build'&&t.revision>prev).length!==1 ||
          probe.engine().manifest.cache.solid_builds || probe.violations.length)throw Error('unexpected geometry');
    },i);
    if(i%100)continue;
    await p.evaluate(()=>probe.settle());
    await cdp.send('HeapProfiler.collectGarbage');
    const row=await p.evaluate(async id=>{
      const m=await import('/customizer/customizer.js');
      const read=r=>new Promise((resolve,reject)=>{r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error);});
      const db=await read(indexedDB.open('part-studio'));
      const record=await read(db.transaction('projects').objectStore('projects').get(id));db.close();
      const f=probe.frames()[0];
      return {live:m.live_bytes(),blocks:m.live_count(),undo:+document.querySelector('#grid-editor').dataset.undo,
        frames:probe.frames().length,uploads:f.total.geometry.uploads,worker:probe.engine().capacity,
        entries:f.entries,resident:f.residentBytes,marks:performance.getEntriesByType('mark').length,
        stored:record.body.length,project:JSON.parse(record.body)};
    },project.id);
    assert.equal(row.project.active,project.active);
    for(const d of row.project.documents)assert.deepEqual(d.design,project.documents[0].design);
    delete row.project;
    const usage=await cdp.send('Storage.getUsageAndQuota',{origin:server.root});
    samples.push({i,...row,db:usage.usageBreakdown.find(v=>v.storageType==='indexeddb')?.usage,
      heap:(await cdp.send('Runtime.getHeapUsage')).usedSize,dom:await cdp.send('Memory.getDOMCounters')});
    write();
  }
}
async function third(){
  await start('?model=washer&debug');await ready();
  await p.click('#create');
  await p.locator('summary').filter({hasText:/^Lab$/}).click();
  await accept('create',()=>p.click('#create-test-stand'));
  const field=p.locator('.parameter-form input[name="/lift"]');
  await field.fill('21');
  await p.locator('#export:disabled').waitFor();
  await field.fill('6');
  await ready();
  assert.equal((await engine()).manifest.configuration.model,'test-stand');
  assert.equal((await engine()).manifest.configuration.parameters.lift,6);
  await accept('fork',()=>click('Open as editable assembly'));
  assert.equal((await engine()).manifest.configuration.model,'assembly');
}
try{
  await ({tour,sample,rollback,third,bench,soak})[mode]();
  assert.deepEqual(errors,[]);write();console.log(mode,'passed',root);
}catch(e){
  if(p&&!p.isClosed()){
    console.error(samples.at(-1),await p.locator('output,[role=alert]').allTextContents());
    await p.screenshot({path:`${root}/failure.png`,fullPage:true});
  }
  throw e;
}finally{await context?.close();server.close();}
