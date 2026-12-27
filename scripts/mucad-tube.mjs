import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

export function tubeSizing(page){
  const form=page.getByRole('form',{name:'Size by opening'});
  return {
    target:form.getByRole('textbox',{name:'Minimum inside width (mm)'}),
    widthMode:form.getByRole('radio',{name:'Width'}),
    wallMode:form.getByRole('radio',{name:'Wall',exact:true}),
    apply:form.getByRole('button',{name:/^Set (width|thickness)$/}),
    hint:form.getByRole('status'),
  };
}

// Check both loops on each end face independently of the catalog projection.
function checkLoops(points,inner,outer,length){
  assert(inner>=2);
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,length]));
  for(const z of [0,length]){
    const corners=points.filter(p=>p[2]===z).map(([x,y])=>[x,y].map(Math.fround).join(','));
    const radii=[inner,outer].map(d=>Math.fround(d/2));
    const expected=radii.flatMap(r=>[-r,r].flatMap(x=>[`${x},${-r}`,`${x},${r}`]));
    assert.deepEqual(new Set(corners),new Set(expected));
  }
}

export async function tube(page,{outer,wall,length},after){
  const {revision,points}=await displayedMesh(page,'tube',after);
  const inner=outer-2*wall;
  checkLoops(points,inner,outer,length);
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-(outer**2-inner**2)*length)<0.01);
  assert.equal(await page.getByRole('status',{name:'Inside width'}).textContent(),`${inner} mm`);
  assert.equal(await page.locator('#derived-dimensions p').textContent(),'Outside width − 2 × Wall thickness');
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,outer,wall,length,inner,volume};
}

async function checkTargets(page){
  const {target,widthMode,wallMode,apply,hint}=tubeSizing(page);
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
  const before=await snapshot();
  assert(await widthMode.isChecked());
  assert(await apply.isDisabled());
  for(const text of ['-','1e1','1.999','2.0001','46.001']){
    await target.fill(text);
    assert.equal(await target.getAttribute('aria-invalid'),'true');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/2 to 46 mm for this wall thickness/);
  for(const [text,expected] of [
    ['2','8 mm · 4'],['46','50 mm · 46'],['17.125','21.125 mm · 17.125'],
  ]){
    await target.fill(text);
    assert.equal(await hint.textContent(),`Outside width: ${expected} mm inside`);
    assert(await apply.isEnabled());
  }
  await widthMode.press('ArrowRight');
  assert(await wallMode.isChecked());
  assert.equal(await target.inputValue(),'17.125');
  assert.equal(await hint.textContent(),'Wall thickness: 1.437 mm · 17.126 mm inside');
  await target.fill('19.001');
  assert.match(await hint.textContent(),/2 to 19 mm for this outside width/);
  assert(await apply.isDisabled());
  for(const [text,expected] of [
    ['2','9 mm · 2'],['2.2','8.9 mm · 2.2'],['19','0.5 mm · 19'],['11','4.5 mm · 11'],
  ]){
    await target.fill(text);
    assert.equal(await hint.textContent(),`Wall thickness: ${expected} mm inside`);
    assert(await apply.isEnabled());
  }
  assert.deepEqual(await snapshot(),before);
  await target.press('Enter');
}

async function checkSizing(page,original){
  const {target,widthMode,wallMode,apply,hint}=tubeSizing(page);
  await pin(page,true);
  await widthMode.check();
  await target.fill('17.25');
  await apply.click();
  const wide=await tube(page,{...original,outer:21.25},original.revision);
  assert(await apply.isDisabled());
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','20 mm → 21.25 mm'],['Inside width','16 mm → 17.25 mm'],
  ]);
  await step(page,'Undo',original.revision);
  await tube(page,original);
  assert.equal(await target.inputValue(),'17.25');
  await step(page,'Redo',wide.revision);
  await tube(page,wide);
  await step(page,'Undo',original.revision);
  await wallMode.check();
  assert.equal(await hint.textContent(),'Wall thickness: 1.375 mm · 17.25 mm inside');
  await apply.click();
  const thin=await tube(page,{...original,wall:1.375},wide.revision);
  assert.equal(thin.inner,wide.inner);
  const diff=await comparison(page);
  assert.deepEqual(diff.measures.map(row=>row[2]),['0.00','0.00','0.00','-1662.50']);
  assert.deepEqual(diff.changes,[
    ['Wall thickness','2 mm → 1.375 mm'],['Inside width','16 mm → 17.25 mm'],
  ]);
  await restorePin(page);
  await tube(page,original);
  // Don't round a finer fixed input to the search grid, even when the
  // opening is indistinguishable from the default at display precision.
  await widthMode.check();
  await target.fill('16');
  assert(await apply.isDisabled());
  await page.locator('input[name="/wall"]').fill('2.0000002');
  const precise=await displayedMesh(page,'tube',thin.revision);
  assert.equal(await page.getByRole('status',{name:'Inside width'}).textContent(),'16 mm');
  assert.equal(await hint.textContent(),'Outside width: 20.001 mm · 16.001 mm inside');
  await target.fill('46');
  assert.match(await hint.textContent(),/2 to 45.999 mm/);
  await page.locator('input[name="/outer"]').fill('8.008');
  const narrow=await displayedMesh(page,'tube',precise.revision);
  await wallMode.check();
  await target.fill('2');
  // Binary64 subtraction puts 8.008 − 2 × 3.004 just below 2. The
  // compiler accepts the exact opening. One more micron fails.
  assert.equal(await hint.textContent(),'Wall thickness: 3.004 mm · 2 mm inside');
  await apply.click();
  const {points}=await displayedMesh(page,'tube',narrow.revision);
  checkLoops(points,2,8.008,40);
  assert(await apply.isDisabled());
  await page.locator('input[name="/wall"]').fill('3.005');
  await page.locator('[data-path="/wall"] [data-finding="microcad.clearance"]').waitFor();
  await restore(page);
  assert.equal(await page.getByRole('status',{name:'Inside width'}).textContent(),'2 mm');
  return [wide,thin];
}

export async function checkTube(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await tube(page,values,samples.at(-1)?.revision));
  const defaults={outer:20,wall:2,length:40};
  const edited={...defaults,wall:3.125};
  const wall=page.locator('input[name="/wall"]');
  const outside=page.locator('input[name="/outer"]');
  const output=page.getByRole('status',{name:'Inside width'});
  const {target,apply,widthMode,hint}=tubeSizing(page);
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Square tube'});
  await sample(defaults);
  assert.deepEqual(await page.locator('.parameter-form input').evaluateAll(nodes=>nodes.map(n=>n.name)),
    ['/outer','/wall','/length']);
  await pin(page);
  await checkTargets(page);
  await page.waitForFunction(()=>window.release);
  assert(await target.isDisabled());
  assert(await widthMode.isDisabled());
  assert(await apply.isDisabled());
  assert.equal(await output.textContent(),'—');
  await wall.fill('3.125');
  await sample(edited);
  await page.evaluate(async ()=>{
    window.release();delete window.release;
    await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())));
  });
  assert.deepEqual(await tube(page,edited),samples[1]);
  assert.deepEqual((await comparison(page)).changes,[
    ['Wall thickness','2 mm → 3.125 mm'],['Inside width','16 mm → 13.75 mm'],
  ]);
  await overlay(page,true);
  await page.screenshot({path:`${dir}/tube.png`});
  await downloadConfig(page,dir,'tube',edited);
  await step(page,'Undo',samples[0].revision);
  await tube(page,defaults);
  await step(page,'Redo',samples[1].revision);
  await tube(page,edited);
  await outside.fill('8.25');
  await sample({...edited,outer:8.25});
  for(const [text,field,code] of [['0','outer','minimum'],['8','wall','microcad.clearance']]){
    await outside.fill(text);
    await page.locator(`[data-path="/${field}"] [data-finding="${code}"]`).waitFor();
    assert.equal(await output.textContent(),'—');
    assert(await target.isDisabled());
    assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  }
  await restore(page);
  await tube(page,{...edited,outer:8.25});
  assert(await target.isEnabled());
  await compareFile(page,`${dir}/tube.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','20 mm → 8.25 mm'],['Inside width','13.75 mm → 2 mm'],
  ]);
  await restorePin(page);
  await tube(page,edited);
  const preset=page.getByRole('combobox',{name:'Preset'});
  await preset.selectOption({label:'Heavy wall'});
  await sample({outer:30,wall:5,length:60});
  await target.fill('2');
  assert.equal(await hint.textContent(),'Wall thickness: 10 mm · 10 mm inside');
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  await sample(defaults);
  samples.push(...await checkSizing(page,samples.at(-1)));
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='tube'));
  assert.deepEqual(jobs.map(j=>j.wall),[2,4.5,3.125,3.125,3.125,3.125,5,2,2,1.375,2.0000002,2.0000002,3.004,3.005]);
  for(const job of jobs)assert.deepEqual(Object.keys(job).sort(),['id','length','outer','revision','wall']);
  return samples;
}
