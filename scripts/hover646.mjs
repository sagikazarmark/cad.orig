// Copy next to browser05.mjs. Use against both built viewers without editing either.
import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';
import {PNG} from 'pngjs';

const server=await serve(process.argv[2]);
const {page,browser,errors}=await session({noGpu:true});
try {
  await page.route('**/favicon.ico',route=>route.fulfill({status:204}));
  await page.goto(server.root);
  const first=page.locator('canvas').first();
  const text=page.getByText(/^Hover: copy/);
  const click=name=>page.getByRole('button',{name,exact:true}).evaluate(b=>{
    if(b.disabled)throw Error('disabled '+b.textContent);
    b.click(); // Don't move the physical pointer away from the test coordinate.
  });
  const settle=()=>page.evaluate(async()=>{
    for(let i=0;i<5;i++)await new Promise(requestAnimationFrame);
  });
  await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
  await click('View tools');
  await settle();
  const {width,height,data}=PNG.sync.read(await first.screenshot({scale:'css'}));
  let point;
  for(let y=70;y<height-50&&!point;y+=4){
    for(let x=45;x<width/2;x+=4){
      if([-6,0,6].every(dx=>[-6,0,6].every(dy=>{
        const i=4*((y+dy)*width+x+dx);
        return data[i+1]-data[i]>55&&data[i+2]>120;
      }))){point={x,y};break;}
    }
  }
  assert(point,'no interior sample');
  const report=async()=>await text.count()?text.innerText():null;
  const move=async p=>first.evaluate((c,p)=>{
    const r=c.getBoundingClientRect();
    c.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse',
      clientX:r.left+p.x,clientY:r.top+p.y}));
  },p);
  const hit=async()=>{
    await settle();
    for(let attempt=0;attempt<4;attempt++){
      await move(point);
      await settle();
      const label=await report();
      if(label)return label;
    }
    throw Error('no hover after four attempts');
  };
  await first.focus();
  console.log(browser.version(),await page.locator('section small').first().getAttribute('title'));
  console.log('initial',await hit());
  await page.keyboard.press('Shift+ArrowLeft');
  await settle();
  const keyboard=await report();
  console.log('after pan',keyboard);
  await page.keyboard.press('Home');
  await settle();
  for(const action of ['Move +1 mm X','Undo move']){
    console.log('before',action,await hit());
    await click(action);
    await settle();
    assert.equal(await report(),null,`stale after ${action}`);
    console.log('after',action,await hit());
    await click('View tools');
    await settle();
    await click('View tools');
    await settle();
    assert.equal(await report(),null,'stale after reopening');
    console.log('reopened',await hit());
  }
  // Keep the relative point inside the new canvas but far from the original ray.
  const adjusted=Math.max(0.35,point.x/(width*.95));
  await page.locator('.views').evaluate((el,n)=>el.style.width=`${100*n}%`,adjusted);
  await page.waitForFunction(w=>document.querySelector('canvas').width<w-10,width);
  await settle();
  const resized=await report();
  await move(point);
  await settle();
  const refreshed=await report();
  console.log('resize stationary / repicked',resized,refreshed);
  assert.deepEqual(errors,[]);
  assert.equal(keyboard,null,'stale after pan');
  assert(!resized||resized===refreshed,'stale after resize');
} finally {
  await browser.close();
  server.close();
}
