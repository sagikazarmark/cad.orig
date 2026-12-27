import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

// Independently measure the bottom, ledge and top loops. A bounding box
// alone cannot distinguish either change to the inside of this frame.
export async function frame(page,{outer,rim,ledge},after){
  const {revision,points}=await displayedMesh(page,'frame',after);
  const recess=outer-2*rim,opening=outer-2*(rim+ledge);
  assert(opening>=4);
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,3,8]));
  for(const [z,widths] of [[0,[outer,opening]],[3,[opening,recess]],[8,[outer,recess]]]){
    const corners=points.filter(p=>p[2]===z).map(([x,y])=>`${x},${y}`);
    const expected=widths.flatMap(d=>[-d/2,d/2].flatMap(x=>[`${x},${-d/2}`,`${x},${d/2}`]));
    assert.deepEqual(new Set(corners),new Set(expected));
  }
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-(8*outer**2-5*recess**2-3*opening**2))<0.01);
  for(const [label,value] of [['Recess width',recess],['Opening width',opening]])
    assert.equal(await page.getByRole('status',{name:label}).textContent(),`${value} mm`);
  assert.deepEqual(await page.locator('#derived-dimensions p').allTextContents(),
    ['Outside width − 2 × Rim width','Recess width − 2 × Ledge width']);
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,outer,rim,ledge,recess,opening,volume};
}

export async function checkFrame(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await frame(page,values,samples.at(-1)?.revision));
  const defaults={outer:60,rim:6,ledge:4};
  const wide={...defaults,rim:8};
  const edited={...wide,ledge:5.125};
  const outside=page.locator('input[name="/outer"]');
  const rim=page.locator('input[name="/rim"]');
  const ledge=page.locator('input[name="/ledge"]');
  const outputs=page.locator('#derived-dimensions output');
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Recessed frame'});
  await sample(defaults);
  await pin(page);
  await rim.fill('8');
  await sample(wide);
  assert.deepEqual((await comparison(page)).changes,[
    ['Rim width','6 mm → 8 mm'],['Recess width','48 mm → 44 mm'],['Opening width','40 mm → 36 mm'],
  ]);
  await overlay(page,true);
  await page.screenshot({path:`${dir}/frame.png`});
  await pin(page,true);
  await ledge.fill('5.125');
  await sample(edited);
  assert.deepEqual((await comparison(page)).changes,[
    ['Ledge width','4 mm → 5.125 mm'],['Opening width','36 mm → 33.75 mm'],
  ]);
  await downloadConfig(page,dir,'frame',edited);
  await step(page,'Undo',samples[1].revision);
  await frame(page,wide);
  await step(page,'Redo',samples[2].revision);
  await frame(page,edited);
  await outside.fill('30.25');
  await sample({...edited,outer:30.25});
  await outside.fill('-');
  await page.locator('#stale-preview').waitFor();
  assert.deepEqual(await outputs.allTextContents(),['—','—']);
  await outside.fill('30');
  await page.locator('[data-path="/ledge"] [data-finding="microcad.clearance"]').waitFor();
  assert.deepEqual(await outputs.allTextContents(),['—','—']);
  await restore(page);
  await frame(page,{...edited,outer:30.25});
  await compareFile(page,`${dir}/frame.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','60 mm → 30.25 mm'],['Recess width','44 mm → 14.25 mm'],['Opening width','33.75 mm → 4 mm'],
  ]);
  await restorePin(page);
  await frame(page,edited);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Wide ledge'});
  await sample({outer:80,rim:8,ledge:10});
  // Rounded intermediate display (68 mm) would incorrectly give 60 mm.
  await rim.fill('6.0000002');
  const {revision}=await displayedMesh(page,'frame',samples.at(-1).revision);
  await ledge.fill('4.0000002');
  await displayedMesh(page,'frame',revision);
  assert.deepEqual(await outputs.allTextContents(),['68 mm','59.999999 mm']);
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='frame'));
  assert.equal(jobs.length,9);
  assert(jobs.every(j=>!('opening' in j || 'recess' in j)));
  return samples;
}
