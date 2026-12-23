// Real release followed by synchronous host blur, then a linked camera
// change while the second view is removed with a queued draw.
import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';
const server=await serve(process.argv[2]);
const {page,browser,errors}=await session({noGpu:true});
try{
  await page.route('**/favicon.ico',r=>r.fulfill({status:204}));
  await page.goto(server.root);
  const first=page.locator('canvas').first();
  const settle=()=>page.evaluate(async()=>{
    for(let i=0;i<5;i++)await new Promise(requestAnimationFrame);
  });
  const readings=()=>page.locator('pre').evaluateAll(nodes=>nodes.map(el=>
    el.textContent.slice(1,-1).split(',').map(Number)));
  await page.waitForFunction(()=>document.querySelectorAll('section svg').length>=2);
  await settle();
  await page.evaluate(()=>{
    window.blurs=0;
    addEventListener('blur',e=>{if(!e.isTrusted)blurs++;});
  });
  const b=await first.boundingBox();
  await page.mouse.click(b.x+b.width/2,b.y+b.height/2);
  await settle();
  assert.deepEqual(errors,[]);
  assert.equal(await page.locator('output').innerText(),'1');
  assert.equal(await page.evaluate(()=>window.blurs),1);
  assert(!await first.evaluate(c=>c.hasPointerCapture(1)));
  const [a,before]=await readings();
  await page.mouse.move(b.x+40,b.y+40);
  await page.mouse.down();
  await page.mouse.move(b.x+100,b.y+40);
  await page.mouse.up();
  await settle();
  const [left,right]=await readings();
  assert.equal(left[0],a[0]+1);
  assert.equal(right[0],before[0]+1);
  assert.equal(left[1],right[1]);
  assert.notEqual(left[1],a[1]);
  const held=await first.evaluate(async c=>{
    const raf=window.requestAnimationFrame.bind(window);
    const calls=[];
    window.requestAnimationFrame=fn=>calls.push(fn);
    try{
      c.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
      await new Promise(raf);
      document.querySelector('button').click();
      await new Promise(raf);
      return [calls.length,document.querySelectorAll('canvas').length];
    }finally{
      window.requestAnimationFrame=raf;
      calls.forEach(fn=>raf(fn));
    }
  });
  await settle();
  assert.deepEqual(held,[1,1]);
  const [remaining,removed]=await readings();
  assert.deepEqual(removed,right);
  assert.equal(remaining[0],left[0]+1);
  assert.notEqual(remaining[1],left[1]);
  await page.getByText('Toggle second').click();
  await page.waitForFunction(()=>document.querySelectorAll('section svg').length>=2);
  await settle();
  const [restored,rejoined]=await readings();
  assert.equal(restored[1],remaining[1]);
  assert.equal(rejoined[1],remaining[1]);
  assert(rejoined[0]>removed[0]);
  assert.deepEqual(errors,[]);
  console.log(browser.version(),{a,before,left,right,remaining,removed,restored,rejoined});
}finally{await browser.close();server.close();}
