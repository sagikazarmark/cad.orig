import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

// Measure the floor and rim independently of the formulas sent to the editor.
export async function cavity(page,model,{width,depth,height,wall},after){
  const {revision,points}=await displayedMesh(page,model,after);
  const corners=(w,d)=>[-w/2,w/2].flatMap(x=>[`${x},${-d/2}`,`${x},${d/2}`]);
  const at=z=>points.filter(p=>p[2]===z);
  const outline=z=>new Set(at(z).map(([x,y])=>`${x},${y}`));
  const levels=[...new Set(points.map(p=>p[2]))].sort((a,b)=>a-b);
  assert.deepEqual(levels,[0,wall,height]);
  const outer=corners(width,depth),inner=corners(width-2*wall,depth-2*wall);
  assert.deepEqual(outline(0),new Set(outer));
  assert.deepEqual(outline(wall),new Set(inner));
  assert.deepEqual(outline(height),new Set([...outer,...inner]));
  const span=i=>{
    const axis=at(wall).map(p=>p[i]);
    return Math.max(...axis)-Math.min(...axis);
  };
  const area=span(0)*span(1),insideHeight=levels[2]-levels[1],capacity=area*insideHeight;
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume+capacity-width*depth*height)<0.01);
  const output=name=>page.getByRole('status',{name,exact:true}).textContent();
  assert.equal(await output('Inside width'),`${span(0)} mm`);
  assert.equal(await output('Floor area'),`${area} mm²`);
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,insideDepth:span(1),insideHeight,area,capacity,volume};
}

export async function tray(page,{width,depth,wall},after){
  const {revision,insideDepth,area,volume}=await cavity(page,'tray',{width,depth,wall,height:20},after);
  assert(area>=600);
  assert.equal(await page.getByRole('status',{name:'Inside depth',exact:true}).textContent(),`${insideDepth} mm`);
  assert.equal(await page.locator('#derived-dimensions p').last().textContent(),'Inside width × Inside depth');
  return {revision,width,depth,wall,area,volume};
}

export async function checkTray(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await tray(page,values,samples.at(-1)?.revision));
  const defaults={width:80,depth:50,wall:3};
  const edited={...defaults,wall:5.125};
  const compact={width:30,depth:31,wall:3};
  const wall=page.locator('input[name="/wall"]');
  const depth=page.locator('input[name="/depth"]');
  const outputs=page.locator('#derived-dimensions output');
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Open tray'});
  await sample(defaults);
  await pin(page);
  await wall.fill('5');
  await sample({...defaults,wall:5});
  assert.deepEqual((await comparison(page)).changes,[
    ['Wall thickness','3 mm → 5 mm'],['Inside width','74 mm → 70 mm'],
    ['Inside depth','44 mm → 40 mm'],['Floor area','3256 mm² → 2800 mm²'],
  ]);
  await overlay(page,true);
  await page.screenshot({path:`${dir}/tray.png`});
  await wall.fill('5.125');
  await sample(edited);
  await downloadConfig(page,dir,'tray',edited);
  await step(page,'Undo',samples[1].revision);
  await tray(page,{...defaults,wall:5});
  await step(page,'Redo',samples[2].revision);
  await tray(page,edited);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Compact'});
  await sample(compact);
  assert.equal(samples.at(-1).area,600);
  await depth.fill('30');
  await page.locator('[data-path="/wall"] [data-finding="microcad.clearance"]').filter({hasText:'600 mm²'}).waitFor();
  assert.deepEqual(await outputs.allTextContents(),['—','—','—']);
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  await restore(page);
  await tray(page,compact);
  await compareFile(page,`${dir}/tray.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes.at(-1),['Floor area','2772.5625 mm² → 600 mm²']);
  await restorePin(page);
  await tray(page,edited);
  // Both inside dimensions round to their defaults. Multiplying the
  // displayed numbers would incorrectly restore the default area too.
  await wall.fill('3.0000002');
  await displayedMesh(page,'tray',samples.at(-1).revision);
  assert.deepEqual(await outputs.allTextContents(),['74 mm','44 mm','3255.999953 mm²']);
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='tray'));
  assert.equal(jobs.length,7);
  for(const job of jobs)assert.deepEqual(Object.keys(job).sort(),['depth','id','revision','wall','width']);
  return samples;
}
