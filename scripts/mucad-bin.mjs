import assert from 'node:assert/strict';
import {cavity} from './mucad-tray.mjs';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin,paused} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

export function sizing(page){
  const form=page.getByRole('form',{name:'Size by capacity'});
  return {
    target:form.getByRole('textbox',{name:'Minimum capacity (mL)'}),
    apply:form.getByRole('button',{name:'Set height'}),
    hint:form.getByRole('status'),
  };
}

async function checkTargets(page){
  const {target,apply,hint}=sizing(page);
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
  const before=await snapshot();
  assert(await apply.isDisabled());
  for(const text of ['-','NaN','1e2','10.0001','1.2.3','9.999','242.501']){
    await target.fill(text);
    assert.equal(await target.getAttribute('aria-invalid'),'true');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/10 to 242.5 mL/);
  assert(await page.getByRole('button',{name:'Download JSON'}).isEnabled());
  await target.fill('100');
  assert.match(await hint.textContent(),/Already set/);
  assert(await apply.isDisabled());
  for(const [text,expected] of [
    ['10','10 mm · 17.5 mL'],['242.5','100 mm · 242.5 mL'],
    ['100.001','43.001 mm · 100.0025 mL'],['125','53 mm · 125 mL'],
  ]){
    await target.fill(text);
    assert.equal(await hint.textContent(),`Outside height: ${expected}`);
    assert(await apply.isEnabled());
  }
  assert.deepEqual(await snapshot(),before);
  await target.press('Enter');
}

export async function bin(page,{side,height,wall},after){
  const {revision,insideHeight,area,capacity,volume}=await cavity(page,'bin',
    {width:side,depth:side,height,wall},after);
  assert(capacity>=10000);
  const output=name=>page.getByRole('status',{name,exact:true}).textContent();
  assert.equal(await output('Inside height'),`${insideHeight} mm`);
  assert.equal(await output('Capacity'),`${capacity} mm³`);
  assert.deepEqual(await page.locator('#derived-dimensions p').allTextContents(),[
    'Outside width − 2 × Wall thickness','Outside height − Wall thickness',
    'Inside width × Inside width','Floor area × Inside height',
  ]);
  return {revision,side,height,wall,area,capacity,volume};
}

export async function checkBin(page,dir){
  const samples=[];
  const sample=async (values,after=samples.at(-1)?.revision)=>samples.push(await bin(page,values,after));
  const defaults={side:56,height:43,wall:3},tall={...defaults,height:53};
  const edited={...tall,wall:3.25},small={side:26,height:28,wall:3};
  const height=page.locator('input[name="/height"]'),wall=page.locator('input[name="/wall"]');
  const outputs=page.locator('#derived-dimensions output');
  const {target,apply,hint}=sizing(page);
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Square bin'});
  await sample(defaults);
  await pin(page);
  await checkTargets(page);
  await sample(tall);
  assert.equal(await height.inputValue(),'53');
  assert(await apply.isDisabled());
  await step(page,'Undo',samples[0].revision);
  await bin(page,defaults);
  assert(await apply.isEnabled());
  await step(page,'Redo',samples[1].revision);
  await bin(page,tall);
  const diff=await comparison(page);
  assert.deepEqual(diff.changes,[
    ['Outside height','43 mm → 53 mm'],['Inside height','40 mm → 50 mm'],
    ['Capacity','100000 mm³ → 125000 mm³'],
  ]);
  assert.deepEqual(diff.measures.at(-1),['Volume (mm³)','34848.00','+6360.00']);
  await overlay(page,true);
  await page.screenshot({path:`${dir}/bin.png`});
  await wall.fill('3.25');
  await sample(edited);
  assert.equal(await hint.textContent(),'Outside height: 54.266 mm · 125.001954 mL');
  await downloadConfig(page,dir,'bin',edited);
  await step(page,'Undo',samples[1].revision);
  await bin(page,tall);
  await step(page,'Redo',samples[2].revision);
  await bin(page,edited);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Small bin'});
  await sample(small);
  assert.equal(samples.at(-1).capacity,10000);
  assert(await apply.isDisabled());
  await target.fill('10');
  assert.match(await hint.textContent(),/Already set/);
  await height.fill('27.999');
  await page.locator('[data-path="/height"] [data-finding="microcad.clearance"]').filter({hasText:'10,000 mm³'}).waitFor();
  await paused(page);
  assert(await target.isDisabled());
  assert.deepEqual(await outputs.allTextContents(),['—','—','—','—']);
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  await restore(page);
  await bin(page,small);
  await compareFile(page,`${dir}/bin.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes.at(-1),['Capacity','121899.9375 mm³ → 10000 mm³']);
  const revision=await restorePin(page);
  await bin(page,edited);
  // Rounded floor area and height would give exactly 125000 mm³.
  await wall.fill('3.000000002');
  const precise=await displayedMesh(page,'bin',revision);
  assert.deepEqual(await outputs.allTextContents(),['50 mm','50 mm','2500 mm²','124999.999975 mm³']);
  await target.fill('125');
  assert.equal(await hint.textContent(),'Outside height: 53.001 mm · 125.0025 mL');
  // Supersede a real sizing result while it is in flight.
  await wall.fill('3');
  await sample(tall,precise.revision);
  await target.fill('72.5');
  await apply.click();
  await page.waitForFunction(()=>window.release);
  assert(await target.isDisabled());
  assert(await apply.isDisabled());
  assert.deepEqual(await outputs.allTextContents(),['—','—','—','—']);
  await height.fill('43');
  await sample(defaults);
  await page.evaluate(async ()=>{
    window.release();delete window.release;
    await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())));
  });
  assert.deepEqual(await bin(page,defaults),samples.at(-1));
  await step(page,'Undo',samples.at(-2).revision);
  await bin(page,tall);
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='bin'));
  assert.deepEqual(jobs.map(j=>j.height),[43,53,53,28,27.999,53,53,53,32,43]);
  for(const job of jobs)assert.deepEqual(Object.keys(job).sort(),['height','id','revision','side','wall']);
  return samples;
}
