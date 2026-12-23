// Offline synthetic input control. Run beside browser05.mjs on a disposable viewer.
import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';
const server=await serve(process.argv[2]);
const {page,browser,errors}=await session({noGpu:true});
try{
  await page.route('**/favicon.ico',route=>route.fulfill({status:204}));
  await page.goto(server.root);
  const cdp=await page.context().newCDPSession(page);
  const canvases=page.locator('canvas');
  const orbit=canvases.first();
  const settle=()=>page.evaluate(async()=>{
    for(let i=0;i<5;i++)await new Promise(requestAnimationFrame);
  });
  const ready=async()=>{
    await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
    await settle();
  };
  const click=name=>page.getByRole('button',{name,exact:true}).evaluate(b=>b.click());
  const read=()=>page.locator('.hover-readout').textContent();
  const acquire=async i=>{
    await settle();
    assert.equal(await read(),'');
    const point=await canvases.nth(i).evaluate(async c=>{
      const box=c.getBoundingClientRect();
      for(const y of [.5,.4,.6,.3,.7])for(const x of [.3,.35,.25,.4,.2,.45]){
        c.dispatchEvent(new PointerEvent('pointermove',{pointerType:'mouse',bubbles:true,
          clientX:box.left+box.width*x,clientY:box.top+box.height*y}));
        await new Promise(requestAnimationFrame);
        await new Promise(requestAnimationFrame);
        if(document.querySelector('.hover-readout').textContent)return {x,y};
      }
    });
    const label=await read();
    assert(point&&/^Hover: copy 1 · face \d+$/.test(label),`acquisition ${i}: ${label}`);
    return label;
  };
  const clear=async i=>{
    await canvases.nth(i).dispatchEvent('pointerleave',{pointerType:'mouse'});
    await settle();
  };
  await ready();
  await click('View tools');
  console.log(browser.version(),await page.locator('section small').first().getAttribute('title'));
  for(const i of [1,2]){
    const label=await acquire(i);
    const preserved=async reason=>{
      await settle();
      assert.equal(await read(),label,reason);
    };
    await clear(0);
    await preserved('unrelated leave');
    for(const key of ['ArrowRight','Home']){
      await orbit.press(key);
      await preserved('unrelated '+key);
    }
    const width=await orbit.evaluate(c=>c.width);
    await orbit.evaluate(c=>c.closest('section').style.width='80%');
    await page.waitForFunction(w=>document.querySelector('canvas').width<w*.9,width);
    await preserved('unrelated resize');
    await orbit.evaluate(c=>c.closest('section').style.width='');
    await page.waitForFunction(w=>document.querySelector('canvas').width===w,width);
    await preserved('unrelated restore');
    await orbit.evaluate(c=>c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
    await page.getByRole('alert').waitFor();
    await preserved('unrelated loss');
    await click('Retry viewport');
    await ready();
    await preserved('unrelated retry');
    await canvases.nth(i).press('ArrowRight');
    await settle();
    assert.equal(await read(),'','source camera did not invalidate');
    await canvases.nth(i).press('Home');
    console.log('source',i,label,'preserved across Orbit leave, keyboard, resize, loss and retry');
  }
  for(const name of ['Perspective','Perspective','Isolate first copy','Isolate first copy']){
    await acquire(1);
    await click(name);
    await settle();
    assert.equal(await read(),'',name);
  }
  const old=await acquire(0);
  // Hold RAF delivery while allowing the component's effect to schedule a draw.
  const held=await page.evaluate(async()=>{
    const original=window.requestAnimationFrame.bind(window);
    const queue=[];
    window.requestAnimationFrame=f=>queue.push(f);
    try{
      [...document.querySelectorAll('button')].find(b=>b.textContent==='Edges').click();
      for(let i=0;i<6&&!queue.length;i++)await new Promise(original);
      const c=document.querySelector('canvas'),b=c.getBoundingClientRect();
      c.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse',
        clientX:b.left+4,clientY:b.top+4}));
      return queue.length;
    }finally{
      window.requestAnimationFrame=original;
      queue.forEach(f=>original(f));
    }
  });
  await settle();
  assert(held>0,'failed to hold draw');
  const stale=await read();
  console.log('one move to background during pending draw',held,old,'=>',stale||'clear');
  await clear(0);
  const before=await acquire(0);
  const framing=()=>orbit.evaluate(c=>{
    const b=c.getBoundingClientRect();
    return {css:[b.width,b.height],pixels:[c.width,c.height],dpr:devicePixelRatio};
  });
  const first=await framing();
  const {width,height}=page.viewportSize();
  await cdp.send('Emulation.setDeviceMetricsOverride',{width,height,mobile:false,deviceScaleFactor:1.75});
  await page.waitForFunction(w=>document.querySelector('canvas').width!==w,first.pixels[0]);
  await settle();
  const second=await framing();
  assert.deepEqual(first.css,second.css);
  assert.notEqual(first.pixels[0]*second.pixels[1],second.pixels[0]*first.pixels[1]);
  const dpr=await read();
  console.log('DPR-only framing',first,second,before,'=>',dpr||'clear');
  assert.deepEqual(errors,[]);
  if(stale||dpr){
    console.error('HOLD: inspect pending-frame or DPR-only hover invalidation');
    process.exitCode=1;
  }
}finally{
  await browser.close();
  server.close();
}
