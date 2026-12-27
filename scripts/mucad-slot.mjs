import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh} from './mucad-frame.mjs';
import {pin,comparison} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay,overlayPath} from './mucad-overlay.mjs';

// Undo the requested rotation on both rims. Mirrored angles remove the
// same volume, so compare every corner in the slot's own coordinates.
export async function slot(page,{angle,length,width,thickness},after){
  const {revision,points}=await displayedMesh(page,'slot',after);
  const radians=angle*Math.PI/180;
  const c=Math.cos(radians),s=Math.sin(radians);
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,thickness]));
  for(const z of [0,thickness]){
    const rim=new Set(),plate=new Set();
    for(const [x,y,h] of points){
      if(h!==z)continue;
      if(Math.abs(x)===30){
        assert.equal(Math.abs(y),18);
        plate.add(`${x},${y}`);
        continue;
      }
      const u=x*c+y*s,v=y*c-x*s;
      assert(Math.abs(Math.abs(u)-length/2)<1e-4);
      assert(Math.abs(Math.abs(v)-width/2)<1e-4);
      assert(Math.abs(y)<=16);
      rim.add(`${Math.sign(u)},${Math.sign(v)}`);
    }
    assert.equal(rim.size,4);
    assert.equal(plate.size,4);
  }
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-thickness*(60*36-length*width))<0.01);
  assert.equal(Number(await page.locator('input[name="/angle"]').inputValue()),angle);
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,angle,length,width,thickness,volume};
}

export async function checkSlot(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await slot(page,values,samples.at(-1)?.revision));
  const angle=page.locator('input[name="/angle"]');
  const slider=page.getByRole('slider',{name:'Slot angle slider'});
  const preset=page.getByRole('combobox',{name:'Preset'});
  const defaults={angle:30,length:32,width:6,thickness:5};
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Slotted plate'});
  await sample(defaults);
  await page.screenshot({path:`${dir}/slot.png`});
  await pin(page);
  await slider.press('ArrowLeft');
  await sample({...defaults,angle:29.5});
  // Drag across zero. The final step depends on the track's pixel width.
  const thumb=await slider.boundingBox();
  const track=await slider.evaluate(el=>el.parentElement.getBoundingClientRect().toJSON());
  const y=thumb.y+thumb.height/2;
  await page.mouse.move(thumb.x+thumb.width/2,y);
  await page.mouse.down();
  // Force an accepted intermediate frame inside this drag.
  await page.mouse.move(track.x+track.width/2,y,{steps:5});
  const midway=await displayedMesh(page,'slot',samples.at(-1).revision);
  await page.mouse.move(track.x+track.width/3,y,{steps:5});
  await page.mouse.up();
  const dragged=Number(await slider.getAttribute('aria-valuenow'));
  assert(dragged<0 && Number.isInteger(dragged*2));
  await sample({...defaults,angle:dragged});
  assert(samples.at(-1).revision>midway.revision);
  await step(page,'Undo',samples[1].revision);
  await slot(page,{...defaults,angle:29.5});
  assert.equal(await slider.getAttribute('aria-valuenow'),'29.5');
  await step(page,'Undo',samples[0].revision);
  await slot(page,defaults);
  await step(page,'Redo',samples[1].revision);
  await step(page,'Redo',samples[2].revision);
  await slot(page,{...defaults,angle:dragged});
  const before=await page.evaluate(()=>window.jobs.length);
  await angle.fill('-91');
  await page.locator('[data-path="/angle"] [data-finding="minimum"]').waitFor();
  assert.equal(await page.evaluate(()=>window.jobs.length),before);
  await angle.fill('80');
  await page.locator('[data-path="/angle"] [data-finding="microcad.clearance"]').waitFor();
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  for(const degrees of [-90,-30,-22.25]){
    await angle.fill(String(degrees));
    await sample({...defaults,angle:degrees});
    const diff=await comparison(page);
    assert.deepEqual(diff.changes,[['Slot angle',`30° → ${degrees}°`]]);
    assert(diff.measures.every(row=>row[2]==='0.00'));
    if(degrees===-30){
      // The pinned slot slopes up to the right while the solid slopes down.
      // In an orthographic Top view its long edges span 32 mm; the outside
      // edges are horizontal or vertical.
      await page.locator('#orientation').selectOption({label:'Top'});
      await overlay(page,true);
      await page.waitForFunction(()=>{
        const {width,height}=document.querySelector('.cad-viewport path[stroke-dasharray]').getBBox();
        return Math.abs(width/height-60/36)<0.001;
      });
      const slopes=[...(await overlayPath(page)).matchAll(/M([\d.]+),([\d.]+)L([\d.]+),([\d.]+)/g)]
        .map(([,x,y,u,v])=>[u-x,y-v]).filter(([dx,dy])=>Math.abs(dx)>Math.abs(dy) && Math.abs(dy)>1);
      assert.equal(slopes.length,4);
      for(const [dx,dy] of slopes)assert(Math.abs(Math.atan(dy/dx)*180/Math.PI-30)<0.01);
      await page.screenshot({path:`${dir}/slot-overlay.png`});
      await overlay(page,false);
    }
  }
  await preset.selectOption({label:'Horizontal'});
  await sample({angle:0,length:48,width:8,thickness:6});
  await preset.selectOption({label:'Clockwise'});
  const clockwise={angle:-45,length:36,width:6,thickness:5};
  await sample(clockwise);
  await downloadConfig(page,dir,'slot',clockwise);
  return samples;
}
