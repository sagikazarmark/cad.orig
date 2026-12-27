import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh} from './mucad-frame.mjs';
import {pin,comparison} from './mucad-compare.mjs';

export async function socket(page,{profile,size,outer,height},after){
  const {revision,points}=await displayedMesh(page,'socket',after);
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,height]));
  for(const z of [0,height]){
    const rim=new Map(),bore=new Map();
    for(const [x,y,h] of points){
      if(h!==z)continue;
      const ring=Math.abs(Math.hypot(x,y)-outer/2)<1e-4?rim:bore;
      ring.set(`${x},${y}`,[x,y]);
    }
    assert(rim.size>12);
    if(profile==='Round'){
      assert(bore.size>12);
      for(const [x,y] of bore.values())assert(Math.abs(2*Math.hypot(x,y)-size)<1e-4);
    }else{
      // Twice the distance from the center to each flat, measured at its midpoint.
      assert.equal(bore.size,profile==='Square'?4:6);
      const angle=([x,y])=>Math.atan2(y,x);
      const corners=[...bore.values()].sort((a,b)=>angle(a)-angle(b));
      for(const [i,[x,y]] of corners.entries()){
        const [u,v]=corners[(i+1)%corners.length];
        assert(Math.abs(Math.hypot(x+u,y+v)-size)<1e-4);
      }
    }
  }
  const opening={Round:Math.PI/4,Square:1,Hexagonal:Math.sqrt(3)/2}[profile]*size**2;
  const volume=Number.parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-height*(Math.PI*outer**2/4-opening))<2);
  assert.equal(await page.locator('select[name="/profile"] option:checked').innerText(),profile);
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,profile,size,outer,height,volume};
}

export async function checkSocket(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await socket(page,values,samples.at(-1)?.revision));
  const shape=page.locator('select[name="/profile"]');
  const preset=page.getByRole('combobox',{name:'Preset'});
  const defaults={profile:'Hexagonal',size:10,outer:20,height:8};
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Socket insert'});
  await sample(defaults);
  const options=await shape.locator('option:enabled').allTextContents();
  assert.deepEqual(options.sort(),['Hexagonal','Round','Square']);
  await page.screenshot({path:`${dir}/socket.png`});
  await page.locator('input[name="/outer"]').fill('14');
  await sample({...defaults,outer:14});
  await pin(page);
  await shape.selectOption({label:'Square'});
  await page.locator('[data-path="/outer"] [data-finding="microcad.clearance"]').waitFor();
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  assert.equal(parseFloat(await page.locator('#volume').textContent()),samples.at(-1).volume);
  await shape.selectOption({label:'Round'});
  await sample({...defaults,profile:'Round',outer:14});
  assert.deepEqual((await comparison(page)).changes,[['Bore shape','Hexagonal → Round']]);
  await preset.selectOption({label:'Small round'});
  await sample({profile:'Round',size:8,outer:12,height:6});
  await preset.selectOption({label:'Deep square'});
  const square={profile:'Square',size:12,outer:22,height:16};
  await sample(square);
  await downloadConfig(page,dir,'socket',square);
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  await sample(defaults);
  return samples;
}
