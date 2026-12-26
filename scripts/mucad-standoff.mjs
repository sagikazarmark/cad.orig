import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';

// Inspect the displayed mesh on both end planes, independently of form state.
export async function standoff(page,{sides,radius,height,drilled},after=0){
  const ready=await page.waitForFunction(after=>{
    const root=document.querySelector('main')?.dataset;
    const view=JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    return document.querySelector('[data-model="standoff"]') && root?.current==='true' &&
      view?.revision===Number(root.revision) && view.revision>after &&
      {revision:view.revision,points:JSON.parse(root.positions)};
  },after);
  const {revision,points}=await ready.jsonValue();
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,height]));
  for(const z of [0,height]){
    const corners=new Set(),rim=new Set();
    for(const [x,y,h] of points){
      if(h!==z)continue;
      const r=Math.hypot(x,y);
      if(Math.abs(r-radius)<1e-4)corners.add(`${x},${y}`);
      else {
        assert(Math.abs(r-3)<1e-4);
        rim.add(`${x},${y}`);
      }
    }
    assert.equal(corners.size,sides);
    assert(drilled?rim.size>12:rim.size===0);
  }
  const area=sides*radius**2*Math.sin(2*Math.PI/sides)/2;
  const volume=Number.parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-height*(area-(drilled?Math.PI*9:0)))<1);
  assert.equal(await page.locator('input[name="/drilled"]').isChecked(),drilled);
  assert.equal(await page.locator('input[name="/sides"]').inputValue(),String(sides));
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,sides,radius,height,drilled,volume};
}

export async function checkStandoff(page,dir){
  const samples=[];
  const sides=page.locator('input[name="/sides"]');
  const drilled=page.locator('input[name="/drilled"]');
  const preset=page.getByRole('combobox',{name:'Preset'});
  const sample=async values=>samples.push(await standoff(page,values,samples.at(-1)?.revision));
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Polygon standoff'});
  const defaults={sides:6,radius:10,height:12,drilled:true};
  await sample(defaults);
  await page.screenshot({path:`${dir}/standoff.png`});
  const jobs=()=>page.evaluate(()=>window.jobs.length);
  const before=await jobs();
  await sides.fill('5.5');
  await page.locator('#stale-preview').waitFor();
  assert.equal(await sides.inputValue(),'5.5');
  await sides.fill('13');
  await page.locator('[data-path="/sides"] [data-finding="maximum"]').waitFor();
  assert.equal(await jobs(),before);
  await sides.fill('3');
  await sample({...defaults,sides:3});
  await page.locator('input[name="/radius"]').fill('6');
  await page.locator('[data-path="/radius"] [data-finding="microcad.clearance"]').waitFor();
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  await drilled.uncheck();
  const triangle={sides:3,radius:6,height:12,drilled:false};
  await sample(triangle);
  await downloadConfig(page,dir,'standoff',triangle);
  await preset.selectOption({label:'Solid square'});
  await sample({sides:4,radius:6,height:10,drilled:false});
  await drilled.check();
  await sample({sides:4,radius:6,height:10,drilled:true});
  await preset.selectOption({label:'Drilled octagon'});
  await sample({sides:8,radius:12,height:20,drilled:true});
  return samples;
}
