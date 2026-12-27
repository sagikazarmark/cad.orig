import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {saveVariation,applyVariation,removeVariation} from './mucad-variations.mjs';

export async function guide(page,{length,height,diameter,paired,pitch},after){
  const {revision,points}=await displayedMesh(page,'guide',after);
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,height]));
  const centers=[];
  for(const z of [0,height]){
    const face=points.filter(p=>p[2]===z);
    const corners=face.filter(([x])=>Math.abs(x)===length/2);
    assert.deepEqual(new Set(corners.map(([x,y])=>`${x},${y}`)),
      new Set([-length/2,length/2].flatMap(x=>[`${x},-12`,`${x},12`])));
    const holes=face.filter(([x])=>Math.abs(x)!==length/2);
    const rings=paired?[holes.filter(([x])=>x<0),holes.filter(([x])=>x>=0)]:[holes];
    for(const [i,ring] of rings.entries()){
      assert(ring.length>12);
      const xs=ring.map(p=>p[0]);
      const center=(Math.min(...xs)+Math.max(...xs))/2;
      assert(Math.abs(center-(paired?(i-0.5)*pitch:0))<1e-4);
      for(const [x,y] of ring)assert(Math.abs(Math.hypot(x-center,y)-diameter/2)<1e-4);
      if(z===0)centers.push(center);
    }
  }
  const volume=parseFloat(await page.locator('#volume').textContent());
  const removed=centers.length*Math.PI*(diameter/2)**2*height;
  assert(Math.abs(volume-(24*length*height-removed))<0.005*removed+0.01);
  assert.equal(await page.locator('input[name="/paired"]').isChecked(),paired);
  const spacing=page.locator('input[name="/pitch"]');
  if(paired)assert.equal(await spacing.inputValue(),String(pitch));
  else assert.equal(await spacing.count(),0);
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,length,height,diameter,centers,volume};
}

export async function checkGuide(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await guide(page,values,samples.at(-1)?.revision));
  const paired=page.locator('input[name="/paired"]');
  const spacing=page.locator('input[name="/pitch"]');
  const preset=page.getByRole('combobox',{name:'Preset'});
  const defaults={length:60,height:10,diameter:6,paired:true,pitch:32};
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Drill guide'});
  await sample(defaults);
  await page.screenshot({path:`${dir}/guide.png`});
  const jobs=()=>page.evaluate(()=>window.jobs.length);
  const before=await jobs();
  await spacing.fill('-');
  await page.locator('#stale-preview').waitFor();
  await paired.uncheck();
  // Invalid controls must stay reachable even when their condition is false.
  assert.equal(await spacing.inputValue(),'-');
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  assert.equal(await jobs(),before);
  await spacing.fill('37.5');
  const single={...defaults,paired:false,pitch:37.5};
  await sample(single);
  const saved=await saveVariation(page,'Single hole');
  await pin(page);
  await downloadConfig(page,dir,'guide',single);
  await paired.check();
  await sample({...defaults,pitch:37.5});
  const clearance=page.locator('[data-path="/pitch"] [data-finding="microcad.clearance"]');
  await spacing.fill('6');
  await clearance.filter({hasText:'between the holes'}).waitFor();
  await spacing.fill('80');
  await clearance.filter({hasText:'at both ends'}).waitFor();
  await paired.uncheck();
  await sample({...single,pitch:80});
  assert.equal(samples.at(-1).volume,samples[1].volume);
  // Both single-hole previews hide spacing, but the saved values differ.
  const diff=await comparison(page);
  assert.deepEqual(diff.changes,[['Hole spacing','37.5 mm → 80 mm']]);
  assert(diff.measures.every(row=>row[2]==='0.00'));
  await compareFile(page,`${dir}/guide.mucad-config.json`);
  assert.deepEqual(await comparison(page),diff);
  await paired.check();
  await clearance.filter({hasText:'at both ends'}).waitFor();
  assert.equal(await spacing.inputValue(),'80');
  await restore(page);
  assert.equal(await paired.isChecked(),false);
  assert.equal(await spacing.count(),0);
  await step(page,'Undo',samples.at(-2).revision);
  await guide(page,{...defaults,pitch:37.5});
  await step(page,'Redo',samples.at(-1).revision);
  await guide(page,{...single,pitch:80});
  await restorePin(page);
  assert.equal(await spacing.count(),0);
  await downloadConfig(page,dir,'guide',single);
  await step(page,'Undo',samples.at(-1).revision);
  await applyVariation(page,'Single hole',saved);
  assert.deepEqual((await comparison(page)).changes,[]);
  await removeVariation(page,'Single hole');
  await step(page,'Undo',samples.at(-1).revision);
  assert.deepEqual(await comparison(page),diff);
  await paired.check();
  await clearance.filter({hasText:'at both ends'}).waitFor();
  assert.equal(await spacing.inputValue(),'80');
  await preset.selectOption({label:'Wide pair'});
  await sample({length:80,height:12,diameter:8,paired:true,pitch:56});
  await preset.selectOption({label:'Single hole'});
  await sample({length:40,height:8,diameter:5,paired:false,pitch:20});
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  await sample(defaults);
  return samples;
}
