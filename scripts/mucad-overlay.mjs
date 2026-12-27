import assert from 'node:assert/strict';

const toggle=page=>page.getByRole('checkbox',{name:'Overlay pinned edges'});
const path='.cad-viewport svg path[stroke-dasharray]';

export async function overlayPath(page){
  const line=page.locator(path).first();
  await line.waitFor({state:'attached'});
  const d=await line.getAttribute('d');
  assert.match(d,/^M[-.\d]+,[-.\d]+L/);
  assert(!/NaN|inf/i.test(d));
  return d;
}

export async function overlay(page,on){
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    const {revision,bounds,triangles,hit,totalBytes}=JSON.parse(document.querySelector('section[data-frame]').dataset.frame);
    return {revision,bounds,triangles,hit,totalBytes,edit:root.edit,jobs:window.jobs?.length,
      volume:document.querySelector('#volume').textContent};
  });
  const before=await snapshot();
  await toggle(page).setChecked(on);
  if(on)await overlayPath(page);
  else await page.locator(path).waitFor({state:'detached'});
  assert.deepEqual(await snapshot(),before);
}

export async function noOverlay(page){
  assert.equal(await page.locator(path).count(),0);
  assert.equal(await toggle(page).count(),0);
}

// Inspect the projected X-ray path itself, then pick through it. In Top the
// two rims of a bore project to one circle and the stock to a rectangle.
export async function plateOverlay(page,dir,[base,wide]){
  assert(!await toggle(page).isChecked());
  const canvas=page.locator('canvas').first();
  const view=page.locator('#orientation');
  await view.selectOption({label:'Top'});
  await overlay(page,true);
  await page.waitForFunction(({path,aspect})=>{
    const {width,height}=document.querySelector(path).getBBox();
    return Math.abs(width/height-aspect)<0.001;
  },{path,aspect:base.width/base.height});
  const top=await overlayPath(page);
  const points=[...top.matchAll(/[ML]([-\d.]+),([-\d.]+)/g)].map(([,x,y])=>[Number(x),Number(y)]);
  const {x,y,width,height}=await page.locator(path).evaluate(el=>{
    const {x,y,width,height}=el.getBBox();
    if(getComputedStyle(el).pointerEvents!=='none')throw Error('Overlay blocks picking');
    if(getComputedStyle(el.ownerSVGElement).filter==='none')throw Error('Missing X-ray line contrast');
    return {x,y,width,height};
  });
  const scale=width/base.width;
  const rim=points.filter(([u,v])=>u>x+1 && u<x+width-1 && v>y+1 && v<y+height-1);
  assert(rim.length>12);
  const xs=rim.map(([u])=>(u-x)/scale);
  const center=(Math.max(...xs)+Math.min(...xs))/2;
  assert(Math.abs(center-base.center)<0.01);
  for(const [u,v] of rim)
    assert(Math.abs(Math.hypot((u-x)/scale-center,(y+height-v)/scale-15)-base.diameter/2)<0.01);
  const box=await canvas.boundingBox();
  assert(Math.abs(x+scale*wide.width/2-box.width/2)<0.05);
  await page.screenshot({path:`${dir}/overlay.png`});
  for(const [at,select] of [[center,true],[wide.center,false]]){
    await canvas.click({position:{x:x+at*scale,y:y+height-15*scale}});
    await page.waitForFunction(select=>!!JSON.parse(document.querySelector('section[data-frame]').dataset.frame).hit===select,select);
  }
  await page.locator('#multi').click();
  await page.waitForFunction(path=>document.querySelectorAll(path).length===3,path);
  assert.equal(new Set(await page.locator(path).evaluateAll(lines=>lines.map(l=>l.getAttribute('d')))).size,3);
  await page.screenshot({path:`${dir}/overlay-views.png`});
  await page.locator('#multi').click();
  await page.waitForFunction(({path,top})=>document.querySelectorAll(path).length===1 &&
    document.querySelector(path).getAttribute('d')===top,{path,top});
  await view.selectOption({label:'Isometric'});
  await page.waitForFunction(({path,top})=>document.querySelector(path).getAttribute('d')!==top,{path,top});
  const iso=await overlayPath(page);
  await page.locator('#projection').click();
  await page.waitForFunction(({path,iso})=>document.querySelector(path).getAttribute('d')!==iso,{path,iso});
  await page.locator('#projection').click();
  await page.waitForFunction(({path,iso})=>document.querySelector(path).getAttribute('d')===iso,{path,iso});
  await page.locator('#edges').click();
  assert.equal(await overlayPath(page),iso);
  await page.locator('#edges').click();
  return {pinnedCenter:center,currentCenter:wide.center,segments:points.length/2,views:3};
}
