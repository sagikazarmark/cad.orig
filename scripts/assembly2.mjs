// Release application, real dedicated worker, real files. Try both renderers.
import {serve,session,diagnostics,frames} from './browser05.mjs';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const dir=process.env.RESULTS||'out/assembly-browser';
await mkdir(dir,{recursive:true});
const server=await serve();
const {page:p,browser,errors}=await session({noGpu:process.env.NO_GPU==='1',replaceDesign:true});
const log={browser:browser.version(),errors,checks:[],placements:[]};
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const field=name=>p.locator(`input[name="${name}"]`);
const action=name=>p.getByRole('button',{name,exact:true}).click();
const select=id=>p.click(`[data-instance="${id}"]`);
const count=()=>p.evaluate(()=>window.buildCount);
const ready=async (after=0)=>{
  await p.waitForFunction(after=>{
    const raw=document.querySelector('main')?.dataset.engine;
    if(!raw)return false;
    const e=JSON.parse(raw);
    const views=[...document.querySelectorAll('section')];
    return e.can_export && e.accepted>after && !document.querySelector('#export').disabled &&
      views.length===3 && views.every(f=>f.dataset.frame && JSON.parse(f.dataset.frame).revision===e.accepted);
  },after);
  return (await engine()).manifest;
};
async function commit(change) {
  const before=await engine();
  await change();
  return ready(before.revision);
}
async function save(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click(id)]);
  await dl.saveAs(dir+'/'+file);
  assert.equal(await dl.failure(),null);
  await ready();
}
async function shot(name,width,height){
  await p.setViewportSize({width,height});
  await p.waitForTimeout(300);
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'horizontal overflow');
  await p.screenshot({path:`${dir}/${name}.png`,fullPage:true});
}
const passed=s=>{log.checks.push(s);console.log('PASS',s)};
try {
  await p.addInitScript(()=>{
    window.buildCount=0;
    window.Worker=class extends Worker{
      postMessage(data,...rest){
        if(data.kind==='build')window.buildCount++;
        if(data.kind==='export' && window.delay){
          window.delay=false;
          setTimeout(()=>super.postMessage(data,...rest),800);
        }else super.postMessage(data,...rest);
      }
    };
    document.addEventListener('click',e=>{
      if(e.target.closest('button[type=submit]'))window.applied=performance.now();
    },true);
  });
  await p.goto(server.root+'/customizer/?model=assembly&multi&debug');
  const first=await ready();
  log.device=await diagnostics(p);
  const generated=await field('/spacing').evaluate(el=>{
    const s=getComputedStyle(el);
    return {height:s.height,radius:s.borderRadius,border:s.borderTopStyle,
      label:el.labels[0]?.textContent};
  });
  assert(parseFloat(generated.height)>=28 && parseFloat(generated.radius)>0 && generated.border==='solid');
  assert.match(generated.label,/Spacing \(mm\)/);
  log.plateControl=generated;
  const legacy=JSON.parse(await readFile('examples/mount.json'));
  const migrated=structuredClone(legacy);
  migrated.model_version=2;
  for (const item of migrated.parameters.instances) {
    item.rotation=[0,0,item.rotation];
    if ('attachment' in first.configuration.parameters.instances[0]) item.attachment=null;
  }
  assert.deepEqual(first.configuration,migrated);
  assert.equal(first.cache.solid_builds,3);
  assert.deepEqual(first.instances.map(i=>i.id),['base','spacer-left','spacer-right','keepout']);
  await save('#bundle','mount.zip');
  await shot('mount',1440,940);
  const builds=await count();
  await select('spacer-left');
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(f=>JSON.parse(f.dataset.frame).hit?.instance===1));
  assert((await frames(p)).every(f=>f.uploaded===0));
  assert.equal(await field('x').inputValue(),'-24');
  const visible=p.getByRole('checkbox',{name:'Show Left spacer'});
  await visible.uncheck();
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(f=>!JSON.parse(f.dataset.frame).hit));
  const hidden=await frames(p);
  await visible.check();
  // Picking deliberately rejects events across a pending scene replacement.
  await p.waitForFunction(before=>[...document.querySelectorAll('section')].every((el,i)=>{
    const frame=JSON.parse(el.dataset.frame);
    return frame.totalBytes>before[i].totalBytes && frame.triangles>before[i].triangles;
  }),hidden);
  const box=await p.locator('canvas').nth(1).boundingBox();
  await p.mouse.click(box.x+box.width/2,box.y+box.height/2);
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(f=>JSON.parse(f.dataset.frame).hit?.instance===0));
  assert.equal(await p.getAttribute('[data-instance=base]','aria-pressed'),'true');
  await p.click('#explode');
  await p.click('#explode');
  await p.click('#fit');
  assert.equal(await count(),builds);
  passed('Three-way picking, list highlight, visibility, camera and exploded view without builds');

  await p.evaluate(()=>window.delay=true);
  let stale=false;
  const download=()=>stale=true;
  p.on('download',download);
  await p.click('#export');
  for(const raw of ['-','10.','1001']){
    await field('x').fill(raw);
    assert(await p.isDisabled('#save') && await p.isDisabled('#export'));
    assert(await p.getByRole('button',{name:'Apply'}).isDisabled());
  }
  await action('Cancel');
  await ready();
  assert(!stale);
  p.off('download',download);
  await field('name').fill('Do not apply');
  await select('spacer-right');
  assert.equal(await field('name').inputValue(),'Right spacer');
  await select('base');
  assert.equal(await field('name').inputValue(),'Mounting plate');
  await field('/spacing').fill('70');
  await p.waitForSelector('[data-finding="plate.margin"]');
  assert(await p.isDisabled('#save') && await p.isDisabled('#bundle'));
  await field('/spacing').fill('48');
  await ready();
  assert.equal(await count(),builds);
  passed('Invalid placement, interrupted export, dirty selection change and cross-field rejection');

  await select('spacer-left');
  await field('/thickness').fill('3.');
  assert(await p.isDisabled('#export'));
  await field('/thickness').fill('3.1');
  await field('/thickness').fill('3.15');
  const shared=await ready();
  assert.equal(shared.cache.solid_builds,1);
  assert.equal(shared.instances[1].part,shared.instances[2].part);
  const undo=await commit(()=>action('Undo'));
  assert.deepEqual(undo.configuration,first.configuration);
  const redo=await commit(()=>action('Redo'));
  assert.deepEqual(redo.configuration,shared.configuration);
  assert.equal(redo.cache.solid_builds,0);
  await select('spacer-right');
  assert.equal(await field('/thickness').inputValue(),'3.15');
  const split=await commit(()=>action('Make independent'));
  assert.equal(split.cache.solid_builds,0);
  assert.notEqual(split.instances[1].part,split.instances[2].part);
  await commit(()=>field('/thickness').fill('6'));
  await select('spacer-left');
  assert.equal(await field('/thickness').inputValue(),'3.15');
  await p.click('[data-add=washer]');
  await p.click('#confirm-insert:enabled');
  const added=await ready();
  assert.equal(added.instances.length,5);
  const duplicate=await commit(async()=>{await action('Duplicate');await p.click('#confirm-insert:enabled')});
  assert.equal(duplicate.instances.length,6);
  assert.equal(duplicate.instances.at(-1).part,duplicate.instances.at(-2).part);
  const reference=await commit(()=>action('All 2 linked copies'));
  assert.equal(reference.parts[reference.instances.at(-1).part].reference,true);
  assert.equal(reference.parts[reference.instances.at(-2).part].reference,true);
  assert.equal(reference.cache.solid_builds,0);
  await commit(()=>action('Undo'));
  await commit(()=>action('Remove'));
  await select(added.instances.at(-1).id);
  const removed=await commit(()=>action('Remove'));
  assert.equal(removed.parts.length,4);
  passed('Shared edits, coalesced undo, redo, make independent, add, duplicate and remove');

  await commit(()=>p.setInputFiles('#import','examples/mount.json'));
  await field('name').fill('Rotated base');
  await field('rotation').fill('17');
  for(let i=1;i<=20;i++){
    await field('x').fill(String(i/10));
    const m=await commit(()=>action('Apply'));
    const start=await p.evaluate(()=>window.applied);
    const f=await frames(p);
    assert(f.every(view=>!view.hit));
    assert.equal(m.instances[0].name,'Rotated base');
    assert.deepEqual(m.instances[0].pose.rotation,[0,0,17]);
    assert.equal(m.instances[0].pose.translation[0],i/10);
    assert.equal(m.cache.solid_builds,0);
    assert.equal(m.cache.mesh_hits,3);
    log.placements.push({revision:m.revision,ms:Math.max(...f.map(v=>v.submitted))-start,
      cache:m.cache,worker:m.timings_ms,uploadTotals:f.map(v=>v.totalBytes)});
  }
  await visible.uncheck();
  await save('#save','edited.json');
  const edited=JSON.parse(await readFile(`${dir}/edited.json`));
  await save('#bundle','edited.zip');
  await p.selectOption('#target','spacer');
  await save('#export','spacer.step');
  assert.equal(await p.locator('#target option[value=clearance]').count(),0);
  await commit(()=>action('Undo'));
  const restored=await commit(()=>p.setInputFiles('#import',`${dir}/edited.json`));
  assert.deepEqual(restored.configuration,edited);
  assert.equal(await field('name').inputValue(),'Rotated base');
  assert(await visible.isChecked());
  await select('spacer-left');
  await p.click('#theme');
  await shot('edited',1440,1024);
  await shot('narrow',360,800);
  await p.setViewportSize({width:1280,height:800});
  await p.setInputFiles('#import',{name:'future.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({...edited,model_version:99}))});
  await p.waitForSelector('.workspace-error [role=alert]:has-text("requires version 2")');
  assert.deepEqual((await engine()).manifest.configuration,edited);
  const cold=await commit(()=>p.click('#restart'));
  assert.equal(cold.cache.solid_builds,3);
  assert.deepEqual(cold.configuration,edited);
  passed('20 placement-only edits, exports, JSON reopen, rejected import and cold restart');
  assert.deepEqual(errors,[]);
} catch(e) {
  log.failure=e.stack;
  console.error(errors,await p.locator('body').innerText());
  await p.screenshot({path:`${dir}/failure.png`});
  throw e;
} finally {
  await writeFile(`${dir}/assembly.json`,JSON.stringify(log,null,2)+'\n');
  await browser.close();
  server.close();
}
