import assert from 'node:assert/strict';
import {cavity} from './mucad-tray.mjs';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin,paused} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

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
  const sample=async values=>samples.push(await bin(page,values,samples.at(-1)?.revision));
  const defaults={side:56,height:43,wall:3},tall={...defaults,height:53};
  const edited={...tall,wall:3.25},small={side:26,height:28,wall:3};
  const height=page.locator('input[name="/height"]'),wall=page.locator('input[name="/wall"]');
  const outputs=page.locator('#derived-dimensions output');
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Square bin'});
  await sample(defaults);
  await pin(page);
  await height.fill('53');
  await sample(tall);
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
  await downloadConfig(page,dir,'bin',edited);
  await step(page,'Undo',samples[1].revision);
  await bin(page,tall);
  await step(page,'Redo',samples[2].revision);
  await bin(page,edited);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Small bin'});
  await sample(small);
  assert.equal(samples.at(-1).capacity,10000);
  await height.fill('27.999');
  await page.locator('[data-path="/height"] [data-finding="microcad.clearance"]').filter({hasText:'10,000 mm³'}).waitFor();
  await paused(page);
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
  await displayedMesh(page,'bin',revision);
  assert.deepEqual(await outputs.allTextContents(),['50 mm','50 mm','2500 mm²','124999.999975 mm³']);
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='bin'));
  assert.equal(jobs.length,7);
  for(const job of jobs)assert.deepEqual(Object.keys(job).sort(),['height','id','revision','side','wall']);
  return samples;
}
