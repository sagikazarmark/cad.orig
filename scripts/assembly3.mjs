// Acceptance tour, exercising the shipped controls, file picker and worker.
import {serve,session,frames,diagnostics} from './browser05.mjs';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const dir=process.env.RESULTS||'out/m3-browser';
await mkdir(dir,{recursive:true});
const server=await serve(process.argv[2]||'dist');
const {page:p,browser,errors}=await session({noGpu:process.env.NO_GPU==='1',replaceDesign:true});
const log={browser:browser.version(),errors,steps:[]};
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const builds=()=>p.evaluate(()=>window.buildCount);
const ready=async (after=0)=>{
  await p.waitForFunction(prev=>{
    const e=JSON.parse(document.querySelector('main')?.dataset.engine||'null');
    const views=[...document.querySelectorAll('section[data-frame]')];
    return e?.can_export && e.accepted>prev && !document.querySelector('#export').disabled &&
      views.length===3 && views.every(f=>f.dataset.frame && JSON.parse(f.dataset.frame).revision===e.accepted);
  },after);
  return (await engine()).manifest;
};
const button=name=>p.getByRole('button',{name,exact:true});
const click=name=>button(name).click();
const select=id=>p.click(`[data-instance="${id}"]`);
const field=name=>p.locator(`input[name="${name}"]`);
const load=path=>p.setInputFiles('#import',path);
async function commit(name,action,warm=false){
  const prev=await engine(), count=await builds();
  await action();
  const m=await ready(prev.revision);
  assert.equal(await builds(),count+1,name);
  if(warm){
    assert.equal(m.cache.solid_builds,0,name);
    assert.equal(m.cache.mesh_hits,m.parts.length,name);
  }
  log.steps.push({name,revision:m.revision,builds:await builds(),instances:m.instances,cache:m.cache,
    views:(await frames(p)).map(f=>({bounds:f.bounds,total:f.total}))});
  console.log('PASS',name);
  return m;
}
async function save(id,file) {
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click(id)]);
  await dl.saveAs(`${dir}/${file}`);
  assert.equal(await dl.failure(),null);
  await ready();
}
async function choose(id,name){
  const select=p.locator('#'+id);
  const value=await select.evaluate((el,name)=>{
    const option=[...el.options].find(o=>o.value===name || o.text.includes(name));
    if(!option)throw Error(`Missing ${name}: ${el.outerHTML}`);
    return option.value;
  },name);
  await select.selectOption(value);
}
async function preview(side) {
  await click('Attach');
  await choose('child-anchor','bottom_center');
  await choose('parent-instance','base');
  await choose('parent-anchor',side+'_hole');
  await click('Preview alignment');
  await button('Confirm attachment').waitFor();
  for (const id of ['save','export','bundle']) assert(await p.isDisabled('#'+id));
}
const check=(m,x,z)=>{
  for(const [i,s] of [[1,-1],[2,1]]){
    assert.deepEqual(m.instances[i].pose.translation,[s*x,0,z]);
  }
};
function close(a,b) {
  assert.equal(a.length,b.length);
  a.forEach((v,i)=>assert(Math.abs(v-b[i])<1e-8,`${a} vs ${b}`));
}
function rotated(x,y,z) {
  for(const [i,degrees] of [23,-37,41].entries()){
    const a=degrees*Math.PI/180,c=Math.cos(a),s=Math.sin(a);
    if(i===0)[y,z]=[c*y-s*z,s*y+c*z];
    if(i===1)[z,x]=[c*z-s*x,s*z+c*x];
    if(i===2)[x,y]=[c*x-s*y,s*x+c*y];
  }
  return [x+3,y-4,z+7];
}
try {
  await p.addInitScript(()=>{
    window.buildCount=0;
    window.Worker=class extends Worker {
      postMessage(d,...args){
        if(d.kind==='build'){
          window.buildCount++;
          if(window.rejectPlacement) {
            window.rejectPlacement=false;
            const design=JSON.parse(d.design);
            design.parameters.instances[0].translation[0]=1001;
            d={...d,design:JSON.stringify(design)};
          }
        }
        super.postMessage(d,...args);
      }
    };
  });
  await p.setViewportSize({width:1500,height:960});
  await p.goto(server.root+'/customizer/?model=assembly&multi&debug');
  await ready();
  log.device=await diagnostics(p);
  // Change position before reloading v1, ensuring migration replaces a live edit.
  await commit('move before import',async()=>{
    await field('y').fill('12');
    await click('Apply');
  },true);
  const first=await commit('open v1',()=>load('examples/mount.json'),true);
  assert.equal(first.configuration.model_version,2);
  check(first,24,4);
  await select('spacer-left');
  const count=await builds();
  await preview('right');
  await p.screenshot({path:`${dir}/align.png`});
  await button('Confirm attachment').locator('..').getByText('Cancel',{exact:true}).click();
  check(await ready(),24,4);
  assert.equal(await builds(),count);
  for(const side of ['left','right']){
    await select('spacer-'+side);
    await preview(side);
    const m=await commit('attach '+side,()=>click('Confirm attachment'),true);
    check(m,24,4);
  }
  await select('base');
  assert(await button('Remove').isDisabled());
  const spaced=await commit('spacing 52',()=>field('/spacing').fill('52'));
  check(spaced,26,4);
  const thick=await commit('thickness 6',()=>field('/thickness').fill('6'));
  check(thick,26,6);
  const measured=await builds();
  await p.click('#measure');
  await p.click('[data-measure="left_hole"]');
  await p.click('[data-measure="right_hole"]');
  log.distance=await p.innerText('#distance');
  assert.match(log.distance,/ΔXYZ 52\.000, 0\.000, 0\.000\s+Analytic · 52\.000 mm/);
  await p.waitForFunction(()=>document.querySelectorAll('[data-marker]').length===6);
  await p.screenshot({path:`${dir}/attached.png`});
  const top=await p.locator('canvas').nth(1).boundingBox();
  await p.mouse.click(top.x+top.width/2,top.y+top.height/2);
  await p.click('[data-measure="right_hole"]');
  log.estimate=await p.innerText('#distance');
  assert.match(log.estimate,/A \(mesh\).*[\s\S]*Mesh estimate/);
  await p.click('#measure');
  assert.equal(await builds(),measured);
  await p.click('#handles');
  await p.click('#snap');
  const moveStart=await frames(p), initialBuilds=await builds();
  const tip=p.locator('[data-handle="tx"]').first();
  const box=await tip.boundingBox();
  const x=box.x+box.width/2,y=box.y+box.height/2;
  await p.mouse.move(x,y);
  await p.mouse.down();
  await p.mouse.move(x+42,y+24,{steps:10});
  await p.waitForSelector('[data-trial=true]');
  assert.equal(await builds(),initialBuilds);
  assert(await p.isDisabled('#export'));
  await p.waitForFunction(start=>[...document.querySelectorAll('section[data-frame]')].every((el,i)=>{
    const f=JSON.parse(el.dataset.frame);
    return f.total.instances.bytes>start[i] && f.revision>0;
  }),moveStart.map(f=>f.total.instances.bytes));
  const moving=await frames(p);
  moving.forEach((f,i)=>assert.deepEqual(f.total.geometry,moveStart[i].total.geometry));
  await p.screenshot({path:`${dir}/move.png`});
  const moved=await commit('snapped drag',()=>p.mouse.up(),true);
  const dx=moved.instances[0].pose.translation[0];
  assert(dx>0 && Number.isInteger(dx));
  close(moved.instances[1].pose.translation,[dx-26,0,6]);
  close(moved.instances[2].pose.translation,[dx+26,0,6]);
  assert.deepEqual((await commit('undo drag',()=>click('Undo'),true)).configuration,thick.configuration);
  assert.deepEqual((await commit('redo drag',()=>click('Redo'),true)).configuration,moved.configuration);
  await commit('restore for offset',()=>click('Undo'),true);
  await p.click('#handles');
  await select('spacer-right');
  const offset=await commit('offset',async()=>{
    await field('z').fill('1.5');
    await click('Apply');
  },true);
  close(offset.instances[2].pose.translation,[26,0,7.5]);
  check(await commit('undo offset',()=>click('Undo'),true),26,6);
  await select('base');
  const rotatedDoc=await commit('noncommuting XYZ and translation',async()=>{
    for (const [name,n] of Object.entries({x:3,y:-4,z:7,rotation_x:23,rotation_y:-37,rotation:41})){
      await field(name).fill(String(n));
    }
    await click('Apply');
  },true);
  for(const [i,x] of [[1,-26],[2,26]])close(rotatedDoc.instances[i].pose.translation,rotated(x,0,6));
  assert.equal(await p.locator('#target option[value=clearance]').count(),0);
  await select('spacer-left');
  const detached=await commit('detach in place',()=>click('Detach in place'),true);
  close(detached.instances[1].pose.translation,rotated(-26,0,6));
  assert(!detached.configuration.parameters.instances[1].attachment);
  const restored=await commit('undo detach',()=>click('Undo'),true);
  assert.deepEqual(restored.configuration,rotatedDoc.configuration);
  await save('#save','edited.json');
  await save('#bundle','edited.zip');
  await p.click('#theme');
  await p.screenshot({path:`${dir}/rotated.png`});
  await commit('redo detach',()=>click('Redo'),true);
  const opened=await commit('reopen',()=>load(`${dir}/edited.json`),true);
  assert.deepEqual(opened.configuration,rotatedDoc.configuration);
  const chain=await commit('three-level chain',()=>load('examples/chain.json'));
  await select('base');
  await p.click('#handles');
  await p.click('#space');
  const arrow=await p.locator('[data-handle="tx"]').first().boundingBox();
  const origin=[arrow.x+arrow.width/2,arrow.y+arrow.height/2];
  await p.mouse.move(...origin);
  await p.mouse.down();
  await p.mouse.move(origin[0]+40,origin[1]-30,{steps:10});
  await p.waitForSelector('[data-trial=true]');
  const shifted=await commit('move chain on rotated local X',()=>p.mouse.up(),true);
  const dy=shifted.instances[0].pose.translation[1]-20;
  assert(Math.abs(dy)>0.1);
  chain.instances.forEach(({pose:{translation:[x,y,z]}},i)=>
    close(shifted.instances[i].pose.translation,[x,y+dy,z]));
  await commit('undo chain motion',()=>click('Undo'),true);
  // Reject the outgoing request in the actual worker. The UI's temporary
  // frame must disappear while the previous accepted bounds remain pickable.
  const prior=await engine(), priorViews=await frames(p);
  await p.evaluate(()=>window.rejectPlacement=true);
  await p.mouse.move(...origin);
  await p.mouse.down();
  await p.mouse.move(origin[0]+40,origin[1]-30,{steps:10});
  await p.waitForSelector('[data-trial=true]');
  assert(await p.locator('#model').evaluate(e=>!!e.closest('[inert]')));
  assert(await p.locator('[data-instance=upper]').evaluate(e=>!!e.closest('[inert]')));
  await p.mouse.up();
  await p.waitForFunction(views=>{
    const e=JSON.parse(document.querySelector('main').dataset.engine);
    return e.failure==='Modeling' && [...document.querySelectorAll('section')].every((el,i)=>{
      const f=JSON.parse(el.dataset.frame);
      return f.revision===views[i].revision && JSON.stringify(f.bounds)===JSON.stringify(views[i].bounds);
    });
  },priorViews);
  assert.equal((await engine()).accepted,prior.accepted);
  assert(await p.isDisabled('#export') && await p.isDisabled('#bundle'));
  const repaired=await commit('undo worker-rejected drag',()=>click('Undo'),true);
  assert.deepEqual(repaired.configuration,chain.configuration);
  await p.click('#handles');
  const child=chain.configuration.parameters.instances.find(i=>i.attachment &&
    chain.configuration.parameters.instances.some(j=>j.id===i.attachment.parent && j.attachment));
  assert(child);
  const before=await builds();
  const cycle=structuredClone(chain.configuration);
  const parent=cycle.parameters.instances.find(i=>i.id===child.attachment.parent);
  parent.attachment.parent=child.id;
  await load({name:'cycle.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(cycle))});
  await p.waitForSelector('.inputs [role=alert]');
  assert.equal(await builds(),before);
  assert.deepEqual((await ready()).configuration,chain.configuration);
  await p.setViewportSize({width:360,height:800});
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await p.screenshot({path:`${dir}/narrow.png`,fullPage:true});
  if(process.env.TOUR==='1'){
    const narrow=await commit('narrow open',()=>load('examples/attached.json'));
    await select('base');
    const x=field('x');
    await x.fill('5.');
    await x.dispatchEvent('keydown',{key:'Escape',isComposing:true,bubbles:true});
    assert.equal(await x.inputValue(),'5.');
    assert(await button('Apply').isDisabled());
    assert(await p.isDisabled('#export'));
    await x.press('Escape');
    await ready();
    assert.equal(await x.inputValue(),'0');
    await x.fill('5');
    const shifted=await commit('narrow apply',()=>button('Apply').press('Enter'),true);
    close(shifted.instances[1].pose.translation,[-19,0,4]);
    assert.deepEqual((await commit('narrow undo',()=>button('Undo').press('Enter'),true)).configuration,narrow.configuration);
    const visibility=p.getByRole('checkbox',{name:'Show Left spacer'});
    await visibility.press('Space');
    assert(!await visibility.isChecked());
    await save('#save','narrow.json');
    // Same-design import resets the editor without a new engine revision.
    const priorBuilds=await builds();
    await load(`${dir}/narrow.json`);
    await p.waitForFunction(()=>document.querySelector('[aria-label="Show Left spacer"]')?.checked);
    assert.deepEqual((await ready()).configuration,narrow.configuration);
    assert(await visibility.isChecked());
    assert(await button('Redo').isDisabled());
    assert.equal(await builds(),priorBuilds);
    log.steps.push({name:'narrow reopen',builds:priorBuilds});
    assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  }
  assert.deepEqual(errors,[]);
  log.pass=true;
} catch(e){
  log.failure=e.stack;
  console.error(errors,await p.locator('body').innerText());
  await p.screenshot({path:`${dir}/failure.png`});
  throw e;
} finally {
  await writeFile(`${dir}/assembly.json`,JSON.stringify(log,null,2)+'\n');
  await browser.close();server.close();
}
