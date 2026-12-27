import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

// Check both loops on each end face independently of the catalog projection.
export async function tube(page,{outer,wall,length},after){
  const {revision,points}=await displayedMesh(page,'tube',after);
  const inner=outer-2*wall;
  assert(inner>=2);
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,length]));
  for(const z of [0,length]){
    const corners=points.filter(p=>p[2]===z).map(([x,y])=>`${x},${y}`);
    const expected=[inner,outer].flatMap(d=>[-d/2,d/2].flatMap(x=>[`${x},${-d/2}`,`${x},${d/2}`]));
    assert.deepEqual(new Set(corners),new Set(expected));
  }
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-(outer**2-inner**2)*length)<0.01);
  assert.equal(await page.getByRole('status',{name:'Inside width'}).textContent(),`${inner} mm`);
  assert.equal(await page.locator('#derived-dimensions p').textContent(),'Outside width − 2 × Wall thickness');
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,outer,wall,length,inner,volume};
}

export async function checkTube(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await tube(page,values,samples.at(-1)?.revision));
  const defaults={outer:20,wall:2,length:40};
  const edited={...defaults,wall:3.125};
  const wall=page.locator('input[name="/wall"]');
  const outside=page.locator('input[name="/outer"]');
  const output=page.getByRole('status',{name:'Inside width'});
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Square tube'});
  await sample(defaults);
  assert.deepEqual(await page.locator('.parameter-form input').evaluateAll(nodes=>nodes.map(n=>n.name)),
    ['/outer','/wall','/length']);
  await pin(page);
  await wall.fill('4.5');
  await page.waitForFunction(()=>window.release);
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
    assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  }
  await restore(page);
  await tube(page,{...edited,outer:8.25});
  await compareFile(page,`${dir}/tube.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','20 mm → 8.25 mm'],['Inside width','13.75 mm → 2 mm'],
  ]);
  await restorePin(page);
  await tube(page,edited);
  const preset=page.getByRole('combobox',{name:'Preset'});
  await preset.selectOption({label:'Heavy wall'});
  await sample({outer:30,wall:5,length:60});
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  await sample(defaults);
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='tube'));
  assert.deepEqual(jobs.map(j=>j.wall),[2,4.5,3.125,3.125,3.125,3.125,5,2]);
  assert(jobs.every(j=>!('inner' in j)));
  return samples;
}
