// Exercise the real file picker, worker reader, manual frame and saved asset.
import {serve,session,diagnostics} from './browser05.mjs';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const out=process.env.RESULTS||'out/reference3';
await mkdir(out,{recursive:true});
const server=await serve(process.argv[2]||'dist');
const {page:p,browser,errors}=await session({noGpu:process.env.NO_GPU==='1',replaceDesign:true});
const log={browser:browser.version(),errors,requests:[],steps:[]};
const ready=async(prev=0)=>{
  await p.waitForFunction(prev=>{
    const e=JSON.parse(document.querySelector('main')?.dataset.engine||'null');
    return e?.failure || (e?.can_export && e.accepted>prev &&
      [...document.querySelectorAll('section')].filter(el=>el.dataset.frame &&
          JSON.parse(el.dataset.frame).revision===e.accepted).length===3);
  },prev);
  const state=await p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
  assert(!state.failure,state.status);
  return state.manifest;
};
const button=name=>p.getByRole('button',{name,exact:true});
async function change(name,action,warm=true) {
  const prev=await p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine).accepted);
  await action();
  const next=await ready(prev);
  log.steps.push({name,cache:next.cache,revision:next.revision,instances:next.instances});
  if(warm)assert.equal(next.cache.solid_builds,0);
  console.log('PASS',name);
  return next;
}
async function save(id,file) {
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click(id)]);
  await dl.saveAs(`${out}/${file}`);
  assert.equal(await dl.failure(),null);
  await ready();
}
async function apply(fields) {
  for(const [name,value] of Object.entries(fields))
    await p.fill(`input[name="${name}"]`,String(value));
  await button('Apply').click();
}
try {
  p.on('request',req=>log.requests.push([req.method(),req.url()]));
  await p.setViewportSize({width:1500,height:960});
  await p.goto(server.root+'/customizer/?model=assembly&multi&debug');
  const initial=await ready();
  log.device=await diagnostics(p);
  for(const buffer of [Buffer.alloc(262145),Buffer.from('bad STEP')]){
    await p.setInputFiles('#reference',{name:'bad.step',mimeType:'model/step',buffer});
    const alert=p.locator('.inputs [role=alert]');
    await alert.waitFor();
    if(buffer.length<256)await p.waitForFunction(()=>document.querySelector('.inputs [role=alert]')?.innerText.includes('/step'));
    assert.equal((await ready()).revision,initial.revision);
  }
  const source=process.env.M35_FIXTURE||'examples/asymmetric.step';
  const audit=!!process.env.M35_FIXTURE;
  assert.equal(await p.locator('#source-save,#source-export').count(),0);
  const imported=await change('import',()=>p.setInputFiles('#reference',source),false);
  const fixture=imported.configuration.parameters.definitions.at(-1);
  const id=imported.configuration.parameters.instances.at(-1).id;
  assert(fixture.reference && imported.parts.at(-1).reference);
  assert.equal(fixture.component.parameters.sha256,createHash('sha256').update(await readFile(source)).digest('hex'));
  assert(await button('Reference only').isDisabled());
  await change('place and rotate',()=>apply({x:50,y:-10,z:8,rotation:90}));
  await p.click('#manual');
  await change('move manual frame',()=>apply({x:4,y:3,z:6,rotation_x:30}));
  await p.click('[data-instance="spacer-left"]');
  await button('Attach').click();
  await p.selectOption('#parent-instance',id);
  await p.selectOption('#parent-anchor','manual');
  await p.selectOption('#child-anchor','bottom_center');
  await button('Preview alignment').click();
  await p.waitForSelector('[data-marker="manual"]');
  await p.screenshot({path:`${out}/reference.png`});
  const attached=await change('attach to reference',()=>button('Confirm attachment').click());
  const pose=attached.instances[1].pose;
  [...pose.translation,...pose.rotation].forEach((v,i)=>assert(Math.abs(v-[47,-6,14,30,0,90][i])<1e-8));
  assert.equal(await p.locator(`#target option[value="${fixture.id}"]`).count(),0);
  if(audit) {
    await p.click('#measure');
    await p.click('[data-measure="bottom_center"]');
    await p.click(`[data-instance="${id}"]`);
    await p.click('[data-measure="manual"]');
    log.distance=await p.innerText('#distance');
    assert.match(log.distance,/Analytic · 0\.000 mm/);
    await p.click('#measure');
    const show=p.getByRole('checkbox',{name:'Show STEP reference'});
    await show.focus();await p.keyboard.press('Space');
    assert(!await show.isChecked());
    await p.selectOption('#format','manifest');
    log.warned=[];
    for (const width of [390,1500]) {
      await p.setViewportSize({width,height:960});
      assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
      for(const [control,warning] of [['save','source-save'],['bundle','source-export'],['export','source-export']]) {
        assert.equal(await p.getAttribute('#'+control,'aria-describedby'),warning);
        const el=p.locator('#'+warning);
        assert(await el.isVisible());
        assert.match(await el.innerText(),/private headers.*hidden.*reference-only/);
        assert(await el.evaluate(e=>e.scrollWidth<=e.clientWidth));
        log.warned.push({width,control,warning});
      }
      if(width===390) {
        await p.locator('#save').focus();
        const [dl]=await Promise.all([p.waitForEvent('download'),p.keyboard.press('Enter')]);
        assert.deepEqual(JSON.parse(await readFile(await dl.path())),attached.configuration);
        await dl.delete();
      }
    }
    await save('#export','manifest.json');
    await p.selectOption('#target','spacer');
    await save('#export','part-manifest.json');
    await p.selectOption('#target','*');
    for(const ext of ['step','glb','3mf','stl']) {
      await p.selectOption('#format',ext);
      assert.equal(await p.getAttribute('#export','aria-describedby'),null);
      await save('#export','assembly.'+ext);
    }
  }
  await save('#save','reference.json');
  await save('#bundle','reference.zip');
  const undone=await change('undo',()=>button('Undo').click());
  if(audit) {
    assert.deepEqual(undone.configuration.parameters.definitions,attached.configuration.parameters.definitions);
    assert.deepEqual((await change('redo',()=>button('Redo').click())).configuration,attached.configuration);
    await change('undo again',()=>button('Undo').click());
  }
  const restored=await change('reopen',()=>p.setInputFiles('#import',`${out}/reference.json`));
  assert.deepEqual(restored.configuration,attached.configuration);
  if(audit) {
    const invalid=structuredClone(restored.configuration);
    invalid.parameters.definitions.at(-1).component.parameters.sha256='0'.repeat(64);
    await p.setInputFiles('#import',{name:'changed.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(invalid))});
    await p.waitForFunction(()=>document.querySelector('.inputs [role=alert]')?.innerText.includes('sha256'));
    assert.deepEqual((await ready()).configuration,attached.configuration);
    const clean=await change('replace',()=>p.setInputFiles('#import','examples/attached.json'),false);
    assert.equal(await p.locator('#source-save,#source-export').count(),0);
    // The exported three-solid STEP passes preflight but must fail in OCCT.
    await p.setInputFiles('#reference',`${out}/assembly.step`);
    await p.waitForFunction(()=>JSON.parse(document.querySelector('main').dataset.engine).failure==='Modeling');
    const failed=await p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
    assert.equal(failed.accepted,clean.revision);
    assert(await p.isDisabled('#export') && await p.isDisabled('#bundle'));
    assert(await p.isVisible('#source-save'));
    log.multiSolid={status:failed.status,accepted:failed.accepted};
    assert.deepEqual((await change('undo multi-solid',()=>button('Undo').click())).configuration,clean.configuration);
    const original=await readFile(source,'ascii');
    const n=original.match(/#\d+\s*=/g).length;
    const padded=total=>original.replace('DATA;', 'DATA;\n'+Array.from({length:total-n},
        (_,i)=>`#${10000+i}=CARTESIAN_POINT('',(0.,0.,0.));\n`).join('')).padEnd(262144);
    const importText=text=>p.setInputFiles('#reference',{name:'boundary.step',mimeType:'model/step',buffer:Buffer.from(text)});
    await importText(padded(4097));
    await p.waitForFunction(()=>document.querySelector('.inputs [role=alert]')?.innerText.includes('4096'));
    const edge=await change('at both inclusive limits',()=>importText(padded(4096)),false);
    assert.equal(edge.configuration.parameters.definitions.at(-1).component.parameters.step,padded(4096));
    assert.deepEqual((await change('undo at limits',()=>button('Undo').click())).configuration,clean.configuration);
  }
  assert(log.requests.every(([method,url])=>method==='GET' && url.startsWith(server.root+'/')));
  assert.deepEqual(errors,[]);
  log.pass=true;
} catch(e) {
  log.failure=e.stack;
  console.error(errors,await p.locator('body').innerText());
  await p.screenshot({path:`${out}/failure.png`});
  throw e;
} finally {
  await writeFile(`${out}/results.json`,JSON.stringify(log,null,2)+'\n');
  await browser.close();server.close();
}
