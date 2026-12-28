// Isolated loopback only. No slicer or network integration.
import {chromium} from 'playwright';
import {serve,args} from './browser05.mjs';
import {observe} from './gestures3.mjs';
import assert from 'node:assert/strict';
import {plateName,platesName} from './download-names.mjs';
import fs from 'node:fs';
import {resolve} from 'node:path';
import {execFileSync} from 'node:child_process';

const root=resolve(process.env.RESULTS||fs.mkdtempSync('out/prepare55-'));
fs.mkdirSync(root,{recursive:true});
console.log(root);
const profile=fs.mkdtempSync(root+'/profile-');
const mode=process.argv[2]||'tour', dist=resolve(process.env.DIST||'dist');
const server=await serve(dist,{'Cache-Control':'no-store'});
let context,p;
const errors=[];
const button=name=>p.locator('#workspace').getByRole('button',{name,exact:true});
const click=name=>button(name).click();
const wait=()=>p.waitForFunction(()=>probe.engine()?.can_export && probe.frames()[0]?.revision===probe.engine().accepted);
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
async function start(route='',old=false){
  await context?.close();
  context=await chromium.launchPersistentContext(profile,{executablePath:process.env.CHROME,args,
    viewport:{width:1440,height:960}});
  await context.addInitScript(observe);
  await context.addInitScript(()=>{
    Object.defineProperty(navigator,'gpu',{value:undefined});
    const orig=HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click=function(){probe.anchor=performance.now();return orig.call(this)};
    for (const name of ['click','pointermove','pointerup']) document.addEventListener(name,()=>probe[name]=performance.now(),true);
  });
  p=await context.newPage();
  p.setDefaultTimeout(15000);
  p.on('dialog',d=>d.accept());
  p.on('pageerror',e=>{errors.push(e.message);console.error(e.message.slice(0,200))});
  p.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,320))});
  const folder=old?resolve(process.env.M5_DIST):dist;
  await p.route('**/*',async r=>{
    const url=new URL(r.request().url());
    if(url.origin!==server.root)return r.abort();
    const file=resolve(folder,'.'+url.pathname+(url.pathname.endsWith('/')?'index.html':''));
    if(!file.startsWith(folder+'/')||!fs.existsSync(file))return r.fulfill({status:404});
    return r.fulfill({path:file,headers:{'Cache-Control':'no-store'}});
  });
  await p.goto(server.root+(old?'/studio/':'/customizer/')+'?debug'+route);
  await p.locator('#projects').waitFor();
}
async function enter(){
  await wait();await p.click('#prepare');await p.locator('#bed').waitFor();
}
async function download(loc,name){
  const [file]=await Promise.all([p.waitForEvent('download'),loc.click()]);
  await file.saveAs(root+'/'+name);
  return file.suggestedFilename();
}
const shot=name=>p.screenshot({path:`${root}/${name}.png`});
async function move(id,dx,dy,esc=false){
  const b=await p.locator('#copy-'+id).boundingBox();
  const x=b.x+b.width/2,y=b.y+b.height/2;
  await p.mouse.move(x,y);await p.mouse.down();
  await p.mouse.move(x+dx,y+dy,{steps:5});
  if(esc)await p.keyboard.press('Escape');
  await p.mouse.up();await p.evaluate(()=>probe.settle());
}
const poses=()=>p.locator('.prep-copy').evaluateAll(ns=>ns.map(n=>n.getAttribute('style')));
const gpu=()=>p.evaluate(()=>[probe.traffic.length,probe.frames()[0].total.geometry.uploads,probe.engine().capacity]);
async function record(){
  return p.evaluate(async()=>{
    const read=r=>new Promise((resolve,reject)=>{r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error)});
    const db=await read(indexedDB.open('part-studio'));
    const rows=await read(db.transaction('projects').objectStore('projects').getAll());
    db.close();return rows;
  });
}
async function risk(){
  const project=JSON.parse(fs.readFileSync('examples/prepare-edited.cadproject.json'));
  const plan=project.documents[0].plan;
  plan.profile.name='Custom';
  plan.profile.keepouts=[[20000,58000,500,500]];
  plan.plates.push(plan.next_plate++);
  plan.copies.push({...plan.copies[4],id:plan.next_copy++,extra:true,plate:2,xy:[5000,5000]});
  await start('&model=washer');await wait();
  await p.click('#projects');
  await p.getByLabel('Import project',{exact:true}).setInputFiles({
    name:'risk.cadproject.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(project))
  });
  await p.waitForFunction(()=>document.querySelector('#projects').textContent.includes('A1 after edits'));
  await saved();
  if(await p.locator('#library').count())await p.click('#close-projects');
  await enter();
  const single=p.locator('#export-plate'), all=p.locator('#export-plates'), ack=p.locator('#accept-import');
  assert.equal(await single.innerText(),'Download plate 1 · 3MF');
  assert.match(await p.innerText('.plate-export'),/5 of 6 included copies on this plate/);
  assert.match(await p.locator('#import-check').innerText(),/-5.246.*|−5.246/);
  assert.ok(await single.isDisabled() && await all.isDisabled());
  const box=()=>p.locator('#copy-1').boundingBox();
  const origin=await box();
  await click('Preview import');
  const scale=(await p.locator('#bed').boundingBox()).height/256;
  assert.ok(Math.abs((await box()).y-origin.y-5.246*scale)<.1);
  await shot('risk');
  await click('Show original');
  await p.evaluate(()=>probe.settle());
  assert.deepEqual(await box(),origin);
  await ack.check();
  await download(single,'ack.3mf');
  await download(all,'ack.zip');
  await click('Plate 2 · 1');
  assert.ok(await single.isEnabled() && await all.isDisabled() && !await ack.isChecked());
  await click('Plate 1 · 5');
  await ack.check();await click('Lock');
  assert.ok(!await ack.isChecked());
  await ack.check();await ack.press('Control+z');
  await p.evaluate(()=>probe.settle());
  assert.ok(!await ack.isChecked() && await button('Lock').isVisible(), 'Undo from acknowledgment');
  await ack.check();await ack.press('Control+Shift+z');
  await p.evaluate(()=>probe.settle());
  assert.ok(!await ack.isChecked() && await button('Unlock').isVisible(), 'Redo from acknowledgment');
  await click('Undo');await ack.check();
  const gap=p.getByLabel('Gap',{exact:true});
  await gap.fill('4');await gap.press('Tab');
  assert.ok(!await ack.isChecked());
  await ack.check();
  await move(4,38,0);
  assert.ok(await single.isDisabled() && await all.isDisabled());
  await ack.check();
  assert.ok(await single.isDisabled() && await all.isDisabled());
  await click('Undo');
  assert.ok(!await ack.isChecked());
  await p.setViewportSize({width:390,height:844});
  await click('Export');
  await p.locator('#import-check').scrollIntoViewIfNeeded();
  assert.ok(await p.locator('.prepare').evaluate(el=>el.scrollWidth<=el.clientWidth));
  await shot('risk-narrow');
}
async function tour(){
  await start('&model=washer');await wait();
  await p.locator('#import').setInputFiles('examples/gridfinity-layout.json');
  await p.waitForFunction(()=>probe.engine()?.manifest?.configuration?.model==='gridfinity-layout');
  await enter();await p.selectOption('select[aria-label=Printer]','Bambu Lab A1');
  await p.click('#arrange');await p.locator('#copy-5').waitFor();
  const initial=await poses();assert.equal(initial.length,5);
  await p.locator('#export-plate').evaluate(el=>Promise.all(el.getAnimations().map(a=>a.finished)));
  await shot('arranged');
  await download(p.locator('#export-plate'),'default.3mf');
  const before=await gpu();
  await move(4,-35,-35,true);assert.deepEqual(await poses(),initial);
  await move(4,38,0);
  assert.ok(await p.locator('#export-plate').isDisabled());
  assert.match(await p.locator('#workspace').innerText(),/collision/);
  await shot('collision');await p.click('#plan-undo');assert.deepEqual(await poses(),initial);
  await move(4,0,-24);await move(5,0,-18);
  const changed=await poses();assert.deepEqual(changed.slice(0,3),initial.slice(0,3));
  assert.notEqual(changed[3],initial[3]);assert.notEqual(changed[4],initial[4]);
  await click('Duplicate');await p.getByText(/1 copy awaiting placement/).waitFor();
  assert.ok(await p.locator('#export-plates').isDisabled());
  await p.click('#plan-undo');assert.equal((await poses()).length,5);
  const field=name=>p.locator('#workspace').getByLabel(name,{exact:true});
  const input=async(name,value)=>{
    await field(name).fill(value);await field(name).press('Tab');
  };
  await input('Gap','-3');
  assert.ok(await p.locator('#export-plate').isDisabled());
  assert.ok(await p.locator('#save-plan').isDisabled());
  await click('Cancel draft');assert.equal(await field('Gap').inputValue(),'5');
  await field('Printer').selectOption('Custom');
  await p.locator('#workspace summary').click();
  await input('Span X','210');await input('Height','240');
  assert.equal(await field('Span X').inputValue(),'210');
  assert.ok(await p.locator('#export-plate').isDisabled());
  await click('Undo');await click('Undo');await click('Undo');
  assert.equal(await field('Printer').inputValue(),'Bambu Lab A1');
  await click('Fix angle');await click('Rotate 90°');
  await p.getByText('Enable quarter turns first').waitFor();
  await click('Undo');
  await click('Lock');await click('Arrange current');
  assert.equal((await poses())[4],changed[4]);
  await click('Undo');await click('Undo');
  assert.deepEqual(await poses(),changed);
  await click('Redo');await click('Undo');
  await p.locator('.prep-row').nth(1).click();
  await click('Rotate 90°');
  for(const [name,value] of [['X','45'],['Y','10']]){
    const input=p.locator('#workspace').getByLabel(name,{exact:true});
    await input.fill(value);await input.press('Tab');
  }
  await click('Validate');
  assert.ok(await p.locator('#export-plate').isEnabled());
  assert.deepEqual(await gpu(),before);
  await click('Perspective');await p.locator('#workspace canvas').waitFor();
  await p.evaluate(()=>probe.settle());await shot('perspective');
  await click('Bed view');await click('Save plan');await saved();
  await download(button('Private backup'),'backup.json');
  const backup=JSON.parse(fs.readFileSync(root+'/backup.json'));
  const doc=backup.documents[0];assert.equal(doc.revision,1);
  assert.deepEqual(doc.design,JSON.parse(fs.readFileSync('examples/gridfinity-layout.json')));
  assert.equal(doc.plan.copies[1].turn,2);
  const final=await poses();const rows=await record();
  if(process.env.M5_DIST){
    await start('',true);
    await p.getByText(/Invalid project JSON/).first().waitFor();
    assert.deepEqual(await record(),rows);
  }
  await start();await saved();await enter();
  assert.deepEqual(await poses(),final);
  assert.match(await download(p.locator('#export-plate'),'edited.3mf'),plateName);
  await download(p.locator('#export-plates'),'edited.zip');
  await p.setViewportSize({width:390,height:844});await shot('narrow');
  assert.ok(await p.locator('.prepare').evaluate(el=>el.scrollWidth<=el.clientWidth));
  const cad=process.env.CAD||resolve(process.env.CARGO_TARGET_DIR||'target','release/cad');
  const report=execFileSync(cad,['prepare','export',root+'/backup.json','--plate','1','--out',root+'/replay','--json']);
  fs.writeFileSync(root+'/edited-report.json',report);
  await p.setViewportSize({width:1440,height:960});
  await click('← Design');
  await p.click('#cell-0-1');
  await p.getByRole('button',{name:'Height +',exact:true}).click();
  await p.waitForFunction(()=>probe.engine().manifest.configuration.parameters.bins[2].bin.height===4);
  await saved();await enter();
  await p.getByText(/Source changed/).waitFor();
  assert.ok(await p.locator('#export-plate').isDisabled());
  await shot('review');
  await click('Review and reconcile');
  assert.equal((await poses()).length,4);
  await p.getByText(/1 copy awaiting placement/).waitFor();
  await click('Arrange all');await click('Save plan');await saved();
  await download(button('Private backup'),'reconciled.json');
  const updated=JSON.parse(fs.readFileSync(root+'/reconciled.json')).documents[0];
  assert.equal(updated.revision,2);assert.equal(updated.plan.revision,2);
  assert.deepEqual(updated.plan.copies.map(c=>c.id),[1,2,3,4,5]);
  await click('← Design');
  await p.click('#projects');
  const multi=process.env.MULTI||'examples/prepare-small.cadproject.json';
  await p.getByLabel('Import project',{exact:true}).setInputFiles(multi);
  await p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally' &&
    document.querySelector('#projects').textContent.includes('Two plates'));
  if(await p.locator('#library').count())await p.click('#close-projects');
  await enter();await click('Plate 2 · 2');
  assert.equal((await poses()).length,2);
  assert.equal(await p.locator('#export-plate').innerText(),'Download plate 2 · 3MF');
  await download(p.locator('#export-plate'),'second.3mf');
  await shot('multi');await download(p.locator('#export-plates'),'multi.zip');
  await p.locator('.prep-row').last().click();
  await field('Move to plate').selectOption('1');
  assert.equal((await poses()).length,4);
  await click('Undo');await click('Plate 2 · 2');
  assert.equal((await poses()).length,2);
  await start('&model=modular-subrack');await enter();await p.click('#arrange');
  await p.getByText(/Oversize restricted/).first().waitFor();
  assert.ok(await p.locator('#export-plates').isDisabled());await shot('oversize');
  await click('← Design');
  await p.getByRole('button',{name:'Fit coupon',exact:true}).click();
  await p.waitForFunction(()=>probe.engine().manifest.configuration.parameters.coupon===true);
  await enter();await p.click('#arrange');
  assert.equal((await poses()).length,4);
  assert.ok(await button('Remove').isDisabled() && await button('Duplicate').isDisabled());
  await download(p.locator('#export-plate'),'coupon.3mf');
  if(process.env.PRIVACY_PROJECT){
    await click('← Design');await p.click('#projects');
    await p.getByLabel('Import project',{exact:true}).setInputFiles(process.env.PRIVACY_PROJECT);
    await p.waitForFunction(()=>document.querySelector('#projects').textContent.includes('private55'));
    await saved();await wait();
    if(await p.locator('#library').count())await p.click('#close-projects');
    await p.getByRole('checkbox',{name:'Show Left spacer'}).uncheck();
    await enter();
    assert.equal((await poses()).length,3);
    assert.match(await download(p.locator('#export-plates'),'public.zip'),platesName);
  }
  assert.deepEqual(errors,[]);
  console.log('Passed: five copies, collision, undo, local moves, rotation, persistence, CLI replay');
}
async function setup(){
  await start('&model=gridfinity-layout');await enter();await p.click('#arrange');
  await click('+ Plate');await click('Plate 1 · 5');
  await p.locator('.prep-row').nth(3).click();
  await click('Save plan');await saved();
}
async function bench(){
  await setup();
  const samples=[];
  await p.evaluate(()=>{
    // Measure through the last observed workspace mutation before two frames.
    const workspace=new MutationObserver(()=>{probe.dom=performance.now()});
    probe.watch=()=>{
      workspace.disconnect();
      workspace.observe(document.querySelector('#workspace'),
        {subtree:true,attributes:true,childList:true,characterData:true});
    };
    probe.watch();
    new MutationObserver(()=>{
      if(!document.getElementById('workspace'))probe.entered=0;
      else if(!probe.entered)probe.entered=performance.now();
    }).observe(document.body,{subtree:true,childList:true});
  });
  for(let n=0;n<20;n++){
    const row={};
    async function time(key,action,type='click'){
      await action();
      await p.evaluate(()=>probe.settle());
      row[key]=await p.evaluate(k=>probe.dom-probe[k],type);assert.ok(row[key]>=0,key);
    }
    await time('plan',()=>p.click('#arrange'));
    await time('validate',()=>click('Validate'));
    await time('switch',()=>click('Plate 2 · 0'));
    await click('Plate 1 · 5');
    await time('turn',()=>click('Rotate 90°'));
    const b=await p.locator('#copy-4').boundingBox();
    const x=b.x+b.width/2,y=b.y+b.height/2;
    await p.mouse.move(x,y);await p.mouse.down();await p.evaluate(()=>probe.settle());
    await time('drag',()=>p.mouse.move(x,y-12),'pointermove');
    await time('drop',()=>p.mouse.up(),'pointerup');
    await download(p.locator('#export-plate'),'last.3mf');
    Object.assign(row,await p.evaluate(()=>({export:probe.anchor-probe.click,worker:probe.engine().artifact.ms})));
    await download(p.locator('#export-plates'),'last.zip');
    row.zip=await p.evaluate(()=>probe.anchor-probe.click);
    await click('← Design');await enter();
    row.reopen=await p.evaluate(()=>probe.entered-probe.click);
    await p.evaluate(()=>probe.watch());
    await p.locator('.prep-row').nth(3).click();
    samples.push(row);
  }
  fs.writeFileSync(root+'/bench.json',JSON.stringify(samples,null,1)+'\n');
}
async function soak(){
  await setup();
  const cdp=await context.newCDPSession(p);
  const initial=await poses(), first=await gpu(), rows=await record(), samples=[];
  for(let i=100;i<=1000;i+=100){
    await p.evaluate(async()=>{
      const buttons=()=>[...document.querySelectorAll('#workspace button')];
      for(let j=0;j<10;j++){
        for(const label of ['Rotate 90°','Undo','Duplicate','Undo','Lock','Undo','Plate 2 · 0','Plate 1 · 5','Remove','Undo']){
          const el=buttons().find(el=>el.textContent===label);
          if(!el||el.disabled)throw Error(label);
          el.click();await new Promise(requestAnimationFrame);
        }
      }
      await probe.settle();
    });
    // Include pointer capture, a real pose commit, storage writes and restoration.
    await move(4,0,-12);
    assert.notDeepEqual(await poses(),initial);
    await click('Save plan');await saved();
    await click('Undo');
    await click('Save plan');await saved();await p.evaluate(()=>probe.settle());
    assert.deepEqual(await poses(),initial);assert.deepEqual(await gpu(),first);
    const records=await record();assert.equal(records.length,rows.length);
    assert.equal(records[0].body,rows[0].body);
    assert.equal(records[0].revision,rows[0].revision+2*i/100);
    assert.notEqual(records[0].previous,records[0].body);
    await cdp.send('HeapProfiler.collectGarbage');
    const counters=await p.evaluate(async()=>{
      const m=await import('/customizer/customizer.js'),f=probe.frames()[0];
      return {live:m.live_bytes(),blocks:m.live_count(),frames:probe.frames().length,
        uploads:f.total.geometry.uploads,worker:probe.engine().capacity,entries:f.entries,resident:f.residentBytes};
    });
    const usage=await cdp.send('Storage.getUsageAndQuota',{origin:server.root});
    samples.push({i,...counters,records:records.length,stored:records[0].body.length,
      previous:records[0].previous.length,revision:records[0].revision,
      db:usage.usageBreakdown.find(v=>v.storageType==='indexeddb')?.usage,
      heap:(await cdp.send('Runtime.getHeapUsage')).usedSize,dom:await cdp.send('Memory.getDOMCounters')});
    fs.writeFileSync(root+'/soak.json',JSON.stringify(samples,null,1)+'\n');
  }
}
// Aggregate only counts and shallow bytes. Heap dumps stay in memory and
// never go into the evidence directory (they contain the whole document).
async function heapTypes(cdp){
  const chunks=[];
  const chunk=event=>chunks.push(event.chunk);
  cdp.on('HeapProfiler.addHeapSnapshotChunk',chunk);
  try{
    await cdp.send('HeapProfiler.takeHeapSnapshot',{reportProgress:false});
  }finally{cdp.off('HeapProfiler.addHeapSnapshotChunk',chunk)}
  const {snapshot,nodes,strings}=JSON.parse(chunks.join(''));
  const {node_fields:fields,node_types:types}=snapshot.meta;
  const kind=fields.indexOf('type'),name=fields.indexOf('name'),size=fields.indexOf('self_size');
  const totals={},watched={};
  function add(record,key,bytes){
    const row=record[key]??=[0,0];
    row[0]++;row[1]+=bytes;
  }
  for(let i=0;i<nodes.length;i+=fields.length){
    const type=types[kind][nodes[i+kind]],label=strings[nodes[i+name]],bytes=nodes[i+size];
    add(totals,type,bytes);
    if(['object','native'].includes(type)&&/^(IDBDatabase|IDBTransaction|IDBRequest|Promise|ArrayBuffer|Worker|HTMLButtonElement|EventListener|Map|Set|WeakMap|MutationObserver|WebAssembly.Memory)$/.test(label)){
      add(watched,label,bytes);
    }
  }
  return {totals,watched};
}
async function endurance(){
  const extended=mode==='compaction',control=mode==='control'||extended, periodic=mode==='periodic';
  const samples=[];
  let baseline, initial, writes=0, generation=0, cdp;
  const saveLog=()=>fs.writeFileSync(`${root}/${mode}.json`,JSON.stringify(samples)+'\n');
  const row=async()=>{
    const records=await record();
    assert.equal(records.length,1);
    return records[0];
  };
  async function capture(i,phase){
    const current=await row();
    assert.equal(current.body,baseline.body);
    assert.equal(current.revision,writes+1);
    assert.ok(current.previous && current.previous!==current.body);
    if(!control)assert.deepEqual(await poses(),initial);
    await cdp.send('HeapProfiler.collectGarbage');
    const memory=control?{}:await p.evaluate(async()=>{
      const m=await import('/customizer/customizer.js'),f=probe.frames()[0];
      return {live:m.live_bytes(),blocks:m.live_count(),frames:probe.frames().length,
        uploads:f.total.geometry.uploads,worker:probe.engine().capacity,entries:f.entries,
        resident:f.residentBytes,requests:probe.traffic.length};
    });
    const usage=await cdp.send('Storage.getUsageAndQuota',{origin:server.root});
    samples.push({i,phase,generation,writes,...memory,stored:current.body.length,previous:current.previous.length,
      revision:current.revision,db:usage.usageBreakdown.find(v=>v.storageType==='indexeddb')?.usage,
      heap:(await cdp.send('Runtime.getHeapUsage')).usedSize,dom:await cdp.send('Memory.getDOMCounters')});
    if(mode==='heap' && phase==='settled' && [500,5000,10000].includes(i))
      samples.at(-1).snapshot=await heapTypes(cdp);
    saveLog();
  }
  async function launch(){
    if(control){
      await context?.close();
      context=await chromium.launchPersistentContext(profile,{executablePath:process.env.CHROME,args});
      p=await context.newPage();
      await p.route(server.root+'/',r=>r.fulfill({contentType:'text/html',body:'<!doctype html>'}));
      await p.goto(server.root+'/');
    }else if(!generation){
      await setup();
      baseline=await row();
      initial=await poses();
    }else{
      await start();await saved();await enter();
      await p.evaluate(()=>probe.settle());
    }
    generation++;
    cdp=await context.newCDPSession(p);
  }
  await launch();
  // Replay only lengths of the exact actual body sequence, in a fresh
  // profile using the production transaction adapter without the Studio UI.
  const sizes=[];
  if(control){
    const used=fs.readFileSync(dist+'/customizer/customizer.js','utf8').match(/['"]\.\/snippets\/([^'"]+\/store\.js)['"]/)[1];
    assert.ok(used);
    const lengths=JSON.parse(fs.readFileSync(process.env.LENGTHS));
    assert.equal(lengths.length,241);
    if(extended){
      const repeat=lengths.slice(1);
      for(let i=1;i<12;i++)lengths.push(...repeat);
    }
    await p.evaluate(async({lengths,used,template})=>{
      const {Library}=await import('/customizer/snippets/'+used);
      const db=new Library(indexedDB);
      let head;
      window.writeRows=async(start,end)=>{
        for(let i=start;i<=end;i++){
          const body=(i%2?'x':'y')+template.repeat(2).slice(0,lengths[i]-1);
          head=await db.change('0'.repeat(32),head,body,'Manufacturing',false);
        }
      };
      await writeRows(0,0);
    },{lengths,used,template:JSON.stringify(JSON.parse(fs.readFileSync('examples/prepare-a1.cadproject.json')))});
    baseline=await row();
  }else sizes.push(baseline.body.length);
  async function committed(){
    await saved();
    const next=await row();
    assert.equal(next.revision,++writes+1);
    sizes.push(next.body.length);
    return next;
  }
  const end=extended?120000:10000;
  for(let i=500;i<=end;i+=500){
    if(control){
      await p.evaluate(w=>writeRows(w+1,w+12),writes);
      writes+=12;
    }else{
      // Exactly 500 edit/navigation actions plus save, deletion and recovery probes.
      for(let chunk=0;chunk<5;chunk++){
        await p.evaluate(async fast=>{
          for(let j=0;j<10;j++){
            for(const label of ['Rotate 90°','Undo','Duplicate','Undo','Lock','Undo','Plate 2 · 0','Plate 1 · 5','Remove','Undo']){
              const el=[...document.querySelectorAll('#workspace button')].find(el=>el.textContent===label);
              if(!el||el.disabled)throw Error(label);
              el.click();
              if(fast)await scheduler.yield();
              else await new Promise(requestAnimationFrame);
            }
          }
        },mode==='heap');
        await click('Rotate 90°');await click('Save plan');await committed();
        await click('Undo');await click('Save plan');
        assert.equal((await committed()).body,baseline.body);
      }
      await click('Delete saved plan');
      const deleted=await committed();
      assert.equal(JSON.parse(deleted.body).project_version,1);
      assert.equal(deleted.previous,baseline.body);
      await click('Undo');await click('Save plan');await committed();
      await click('← Design');await enter();await p.evaluate(()=>probe.settle());
      fs.writeFileSync(root+'/lengths.json',JSON.stringify(sizes));
    }
    if(!extended || i%2500===0)await capture(i,'settled');
    if((periodic && i%2500===0)||i===end){
      await p.waitForTimeout(5000);
      await capture(i,'idle');
      await launch();
      await capture(i,'restart');
    }
  }
}
try{
  await ({tour,risk,bench,soak,sequential:endurance,periodic:endurance,control:endurance,compaction:endurance,heap:endurance})[mode]();
  assert.deepEqual(errors,[]);
}catch(e){
  if(p&&!p.isClosed()){
    console.error((await p.locator('body').innerText()).slice(-920));
    await shot('failure');
  }
  throw e;
}finally{await context?.close();server.close()}
