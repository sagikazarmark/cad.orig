// Release tour, timings and separate allocator replay. Local assets only.
import {serve,session,diagnostics,args} from './browser05.mjs';
import {observe} from './gestures3.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';

const mode=process.argv[2]||'tour', root=process.env.RESULTS||'out/m4';
fs.mkdirSync(root,{recursive:true});
const server=await serve(process.argv[3]||'dist');
const {page:p,browser,errors}=await session({noGpu:true,replaceDesign:true});
const cdp=await p.context().newCDPSession(p);
const log={mode,browser:browser.version(),args,cpu:os.cpus()[0].model,started:new Date().toISOString(),samples:[]};
const save=()=>fs.writeFileSync(`${root}/${mode}.json`,JSON.stringify(log,null,1)+'\n');
const read=f=>JSON.parse(fs.readFileSync(f));
const button=name=>p.getByRole('button',{name,exact:true});
const click=name=>mode==='soak'?button(name).evaluate(b=>{assertEnabled(b);b.click();
  function assertEnabled(b){if(b.disabled)throw Error('disabled '+b.textContent);}
}):button(name).click();
const select=(id,v)=>p.selectOption('#'+id,v);
const load=path=>p.setInputFiles('#import',path);
const shot=async name=>{
  await p.evaluate(()=>probe.settle());
  await p.screenshot({path:`${root}/${name}.png`,fullPage:true});
};
const engine=()=>p.evaluate(()=>probe.engine());
const position=(m,id)=>m.instances.find(i=>i.id===id).pose.translation;
let revision=0,geometry=0;
async function accept(action,op,warm=false){
  if(op)await op();
  await p.waitForFunction(prev=>{
    const e=probe.engine();
    return e?.failure || (e?.can_export && e.accepted>prev && probe.first?.revision===e.accepted);
  },revision);
  const {e,f,traffic,violations,input}=await p.evaluate(()=>({e:probe.engine(),f:probe.first,
    traffic:probe.traffic.splice(0),violations:probe.violations.splice(0),input:probe.input||0}));
  assert(!e.failure,e.status);
  assert.deepEqual(violations,[]);
  assert.equal(e.accepted,revision+1,action);
  assert.equal(traffic.filter(t=>t.kind==='build').length,1,action);
  const m=e.manifest, cache=m.cache;
  const uploads=f.total.geometry.uploads-geometry;
  if(warm){
    assert.equal(cache.solid_builds+cache.mesh_misses,0,action);
    assert.equal(uploads,0,action);
  }
  geometry=f.total.geometry.uploads;
  revision=e.accepted;
  if(mode!=='soak'){
    const row={action,ms:f.submitted-input,dispatch:e.start-input,worker:e.build,solid:e.timings.solid,
      mesh:e.timings.mesh,builds:cache.solid_builds,hits:cache.mesh_hits,misses:cache.mesh_misses,uploads};
    assert(row.ms>0 && row.dispatch>=0,JSON.stringify(row));
    log.samples.push(row);
  }
  return m;
}
async function start(){
  revision=geometry=0;
  await p.goto(server.root+(mode==='rack' || (mode==='bench' && process.env.M45_CONTROL==='base') ? '/studio/' : '/customizer/')+'?model=modular-subrack&debug');
  const m=await accept('load');
  log.display=await diagnostics(p);
  assert.deepEqual(position(m,'b-guide'),[32.5,0,0]);
  return m;
}
async function download(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#'+id)]);
  if(file)await dl.saveAs(`${root}/${file}`);
  if(mode==='bench'||mode==='rack'){
    const t=await p.evaluate(()=>probe.anchor-probe.input);
    assert(t>0);
    log.samples.push({action:id==='prototype'?'coupon ZIP':'STEP',ms:t,...(mode==='rack'?{export_worker:(await engine()).artifact.ms}:{})});
  }
  await p.waitForFunction(()=>probe.engine().can_export);
}
async function fit(){
  await select('channel_dmm','29');
  await select('nut_dmm','61');
  await select('bore_dmm','38');
  const m=await accept('fit',()=>click('Apply'));
  assert.equal(m.subrack.profile,'C29-N61-D38');
}
async function invalid(){
  const before=await engine();
  await p.fill('#bay-slot','5.');
  await p.locator('#rack [role=alert]').waitFor();
  assert(await p.locator('#bay-slot').evaluate(e=>e.value==='5.' && document.activeElement===e));
  for(const id of ['save','bundle','export','rack-apply','fork']){
    if(await p.locator('#'+id).count())assert(await p.isDisabled('#'+id));
  }
  if(mode==='tour')await shot('invalid');
  await p.keyboard.press('Escape');
  await p.waitForFunction(()=>probe.engine().can_export);
  assert.equal((await engine()).revision,before.revision);
}
async function tour(){
  await p.setViewportSize({width:1500,height:1040});
  const first=await start();
  await shot('default');
  await click('Isolate bays');
  assert.equal(await p.locator('.part input:not(:checked)').count(),3);
  const span=()=>p.locator('.measure').first().innerText();
  const startSpan=await span();
  await p.click('[data-bay=b]');
  await p.fill('#bay-slot','6');
  await p.waitForFunction(()=>!probe.engine().can_export && probe.frames()[0].submitted>=probe.input);
  assert.equal(parseFloat(await span()),parseFloat(startSpan)+5);
  assert.equal(await p.evaluate(()=>probe.traffic.length),0);
  assert.equal(await p.evaluate(()=>probe.frames()[0].total.geometry.uploads),geometry);
  await shot('draft');
  await p.keyboard.press('Escape');
  await p.waitForFunction(()=>probe.engine().can_export);
  assert.equal(await span(),startSpan);
  await download('bundle','default.zip');
  await click('Show all parts');
  await p.click('[data-bay=b]');
  await invalid();
  await p.fill('#bay-slot','4');
  await p.getByText(/overlaps another/).waitFor();
  await click('Cancel');
  await p.fill('#bay-slot','6');
  await p.waitForFunction(()=>!probe.engine().can_export);
  await p.keyboard.press('Escape');
  const move=await accept('move',()=>click('+5 mm'),true);
  assert.deepEqual(position(move,'b-guide'),[37.5,0,0]);
  assert.deepEqual(position(first,'a-device'),position(move,'a-device'));
  await accept('undo',()=>click('Undo'),true);
  await accept('redo',()=>click('Redo'),true);
  const swapped=await accept('swap',()=>click('Swap with next + repack'),true);
  assert.equal(position(swapped,'b-guide')[0],7.5);
  assert.equal(position(swapped,'a-guide')[0],37.5);
  assert.equal(await p.getAttribute('[data-bay=b]','aria-pressed'),'true');
  await shot('swapped');
  await download('bundle','swapped.zip');
  await select('frame','Printed4U');
  const frame=await accept('frame',()=>click('Apply'));
  assert.equal(frame.bounds[1][2],143);
  await fit();
  await download('bundle','fit.zip');
  await download('save','fit.json');
  const source=read(`${root}/fit.json`);
  assert.equal(source.parameters.frame,'Printed4U');
  await accept('add',()=>click('Add bay'));
  await p.fill('#bay-slots','6');
  await select('device','Slim12');
  await p.fill('#bay-label','Spare');
  const edited=await accept('width',()=>click('Apply'));
  assert.equal(edited.configuration.parameters.bays[2].label,'Spare');
  await accept('remove',()=>click('Remove'));
  await accept('coupon',()=>click('Fit coupon'));
  await p.locator('#prototype').scrollIntoViewIfNeeded();
  await shot('coupon');
  await p.fill('#provenance','M4_PRIVATE_SENTINEL');
  await accept('record',()=>click('Apply'),true);
  await download('bundle','coupon.zip');
  await download('prototype','prototype.zip');
  await select('format','3mf');
  await download('export','coupon.3mf');
  await select('target','slide');
  await download('export','slide.3mf');
  const opened=await accept('reopen',()=>load(`${root}/fit.json`));
  assert.deepEqual(opened.configuration,source);
  const fork=await accept('fork',()=>click('Open as editable assembly'),true);
  assert.equal(fork.configuration.model_version,2);
  await p.click('[data-instance="a-guide"]');
  await p.fill('input[name=x]','35');
  const shifted=await accept('fork move',()=>click('Apply'),true);
  assert.equal(position(shifted,'a-device')[0],47.5);
  await accept('undo fork',()=>click('Undo'),true);
  await accept('redo fork',()=>click('Redo'),true);
  await shot('fork');
  await download('save','fork.json');
  await download('source','source.json');
  assert.deepEqual(read(`${root}/source.json`),source);
  await accept('recover',()=>click('Return to subrack'),true);
  const reopened=await accept('open fork',()=>load(`${root}/fork.json`),true);
  assert.deepEqual(reopened.instances,shifted.instances);
  await download('bundle','fork.zip');
  for(let i=0;i<3;i++){
    await accept('switch',()=>select('model','washer'));
    await accept('switch back',()=>select('model','modular-subrack'));
  }
  await p.setViewportSize({width:360,height:800});
  await p.click('#theme');
  await p.fill('#bay-label','Bench');
  await accept('narrow keyboard',()=>button('Apply').press('Enter'),true);
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await shot('narrow');
  const large=structuredClone(first.configuration);
  large.parameters.bays=Array.from({length:10},(_,i)=>({...large.parameters.bays[0],slot:5*i,id:`k${i}`,label:`Bay ${i}`}));
  const open=()=>load({name:'scale.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(large))});
  await open();
  await p.getByText(/33 occurrences/).waitFor();
  assert.equal((await engine()).revision,revision);
  large.parameters.bays.at(-1).device='Empty';
  const max=await accept('32 occurrences',open);
  assert.equal(max.instances.length,32);
  await download('bundle','scale.zip');
}
async function bench(){
  await cdp.send('Network.enable');
  await cdp.send('Network.setCacheDisabled',{cacheDisabled:true});
  for(let i=0;i<20;i++){
    await start();
    await p.click('[data-bay=b]');
    await p.evaluate(()=>probe.settle());
    await p.fill('#bay-slot','6');
    await p.waitForFunction(()=>!probe.engine().can_export && probe.frames()[0].submitted>=probe.input);
    const draft=await p.evaluate(()=>({frame:probe.frames()[0],input:probe.input,builds:probe.traffic.length}));
    assert.equal(draft.frame.revision,revision);
    assert.equal(draft.builds,0);
    assert.equal(draft.frame.total.geometry.uploads,geometry);
    log.samples.push({action:'draft',ms:draft.frame.submitted-draft.input});
    await p.keyboard.press('Escape');
    await p.waitForFunction(()=>probe.engine().can_export);
    await accept('move',()=>click('+5 mm'),true);
    await accept('swap',()=>click('Swap with next + repack'),true);
    await fit();
    await select('frame','Printed4U');
    await accept('frame',()=>click('Apply'));
    await accept('return',()=>click('Undo'));
    await accept('fork',()=>click('Open as editable assembly'),true);
    await download('export');
    await p.click('[data-instance="a-guide"]');
    await p.fill('input[name=x]','35');
    await accept('fork move',()=>click('Apply'),true);
    await accept('recover',()=>click('Return to subrack'),true);
    await accept('add',()=>click('Add bay'));
    await p.fill('#bay-slots','7');
    await accept('width',()=>click('Apply'));
    await select('device','Slim12');
    await accept('device',()=>click('Apply'));
    await accept('remove',()=>click('Remove'));
    await accept('coupon',()=>click('Fit coupon'));
    await download('prototype');
    await accept('field',()=>click('Field study'));
    save();
  }
}
async function soak(){
  await start();
  await p.click('[data-bay=b]');
  for(let i=1;i<=1000;i++){
    const m=await accept('motion',()=>click(i%2?'+5 mm':'−5 mm'),true);
    assert.equal(position(m,'b-device')[0],i%2?45:40);
    if(i%20===0){
      await invalid();
      await accept('undo',()=>click('Undo'),true);
      await accept('redo',()=>click('Redo'),true);
    }
    if(i%100)continue;
    await p.evaluate(()=>probe.settle());
    await cdp.send('HeapProfiler.collectGarbage');
    const sample=await p.evaluate(async()=>{
      const a=await import('/customizer/customizer.js'),e=probe.engine(),h=document.querySelector('#rack').dataset;
      return {live:a.live_bytes(),blocks:a.live_count(),undo:+h.undo,redo:+h.redo,worker:e.capacity,
        ui:testMemory.buffer.byteLength,marks:performance.getEntriesByType('mark').length,
        measures:performance.getEntriesByType('measure').length,geometry:probe.frames()[0].total.geometry};
    });
    assert.equal(sample.marks+sample.measures,0);
    assert.equal(sample.undo,64);
    log.samples.push({i,...sample,heap:(await cdp.send('Runtime.getHeapUsage')).usedSize,dom:await cdp.send('Memory.getDOMCounters')});
    save();
  }
}
try{
  await p.addInitScript(observe);
  await p.addInitScript(()=>{
    new MutationObserver(records=>{
      for(const {target} of records)if(target.matches('section')&&target.dataset.frame){
        const f=JSON.parse(target.dataset.frame);
        if(f.revision!==probe.first?.revision)probe.first=f;
      }
    }).observe(document,{subtree:true,attributes:true,attributeFilter:['data-frame']});
    for(const ev of ['click','input','keydown'])document.addEventListener(ev,()=>probe.input=performance.now(),true);
    const orig=HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click=function(){probe.anchor=performance.now();return orig.call(this);};
  });
  await ({tour,bench,soak,rack:bench})[mode]();
  assert.deepEqual(errors,[]);
  log.finished=new Date().toISOString();
  save();
  console.log(mode,log.samples.length,log.display);
}catch(e){
  console.error(errors.slice(-3),log.samples.at(-1),await p.locator('output').allTextContents());
  await p.screenshot({path:`${root}/failure.png`});
  throw e;
}finally{await browser.close();server.close();}
