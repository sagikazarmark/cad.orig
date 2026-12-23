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
  await page.evaluate(()=>{
    const proto=WebGL2RenderingContext.prototype;
    window.draws=[0,0,0];
    for(const name of ['drawElements','drawElementsInstanced']){
      const draw=proto[name];
      proto[name]=function(...args){
        const ret=draw.apply(this,args);
        const i=[...document.querySelectorAll('canvas')].indexOf(this.canvas);
        if(i>=0)window.draws[i]++;
        return ret;
      };
    }
  });
  const axes=()=>page.locator('section').first().locator('line[x1="50"][y1="50"]')
    .evaluateAll(lines=>lines.map(l=>[l.getAttribute('x2'),l.getAttribute('y2')]));
  const settle=()=>page.evaluate(async()=>{
    for(let i=0;i<5;i++)await new Promise(requestAnimationFrame);
  });
  const ready=async()=>{
    await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
    await settle();
  };
  const click=name=>page.getByRole('button',{name,exact:true}).evaluate(b=>b.click());
  const read=()=>page.locator('.hover-readout').textContent();
  const points=[];
  const acquire=async (i,mouse=false)=>{
    await settle();
    assert.equal(await read(),'');
    const point=await canvases.nth(i).evaluate(async (c,mouse)=>{
      const box=c.getBoundingClientRect();
      for(const y of [.5,.4,.6,.3,.7])for(const x of [.3,.35,.25,.4,.2,.45]){
        if(mouse&&document.elementFromPoint(box.left+box.width*x,box.top+box.height*y)!==c)continue;
        c.dispatchEvent(new PointerEvent('pointermove',{pointerType:'mouse',bubbles:true,
          clientX:box.left+box.width*x,clientY:box.top+box.height*y}));
        await new Promise(requestAnimationFrame);
        await new Promise(requestAnimationFrame);
        if(document.querySelector('.hover-readout').textContent)return {x,y};
      }
    },mouse);
    const label=await read();
    assert(point&&/^Hover: copy 1 · face \d+$/.test(label),`acquisition ${i}: ${label}`);
    points[i]=point;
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
    const home=await axes();
    assert.equal(home.length,3);
    for(const key of ['ArrowRight','Home']){
      await orbit.press(key);
      await preserved('unrelated '+key);
      if(key==='Home')assert.deepEqual(await axes(),home);
      else assert.notDeepEqual(await axes(),home);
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
    const source=canvases.nth(i);
    await acquire(i);
    const full=await source.evaluate(c=>c.width);
    await source.evaluate(c=>c.closest('section').style.width='80%');
    await page.waitForFunction(([i,w])=>document.querySelectorAll('canvas')[i].width<w*.9,[i,full]);
    await settle();
    assert.equal(await read(),'','source resize did not invalidate');
    await source.evaluate(c=>c.closest('section').style.width='');
    await page.waitForFunction(([i,w])=>document.querySelectorAll('canvas')[i].width===w,[i,full]);
    await acquire(i);
    await source.evaluate(c=>c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
    await page.getByRole('alert').waitFor();
    await settle();
    assert.equal(await read(),'','source loss did not invalidate');
    await click('Retry viewport');
    await ready();
    assert.equal(await acquire(i),label,'changed face after retry');
    await clear(i);
    console.log('source',i,'cleared on own resize and loss, reacquired after retry');
  }
  for(const name of ['Perspective','Perspective','Isolate first copy','Isolate first copy']){
    await acquire(1);
    await click(name);
    await settle();
    assert.equal(await read(),'',name);
  }
  await acquire(0);
  await orbit.evaluate(c=>{
    const b=c.getBoundingClientRect();
    c.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse',
      clientX:b.left+4,clientY:b.top+4}));
  });
  await settle();
  assert.equal(await read(),'','background control picked geometry');
  // Hold RAF delivery while allowing the component's effect to schedule a draw.
  const pendingMove=async(i,point)=>{
    const count=await page.evaluate(i=>window.draws[i],i);
    const held=await canvases.nth(i).evaluate(async(c,{i,point})=>{
      const original=window.requestAnimationFrame.bind(window);
      const queue=[];
      window.requestAnimationFrame=f=>queue.push(f);
      try{
        [...document.querySelectorAll('button')].find(b=>b.textContent==='Edges').click();
        for(let j=0;j<6&&queue.length<3;j++)await new Promise(original);
        const b=c.getBoundingClientRect();
        c.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse',
          clientX:b.left+(point?b.width*point.x:4),clientY:b.top+(point?b.height*point.y:4)}));
        return {pending:queue.length,draws:window.draws[i]};
      }finally{
        window.requestAnimationFrame=original;
        queue.forEach(f=>original(f));
      }
    },{i,point});
    await settle();
    assert(held.pending>=3&&held.draws===count,'failed to hold linked draw');
    assert(await page.evaluate(i=>window.draws[i],i)>count,'no submission after releasing RAF');
    return read();
  };
  let stale=false;
  for(const i of [0,1,2]){
    const old=await acquire(i);
    const p=points[i];
    assert.equal(await pendingMove((i+1)%3,null),old,'unrelated pending miss cleared source');
    for(const point of [p,null]){
      const label=await pendingMove(i,point);
      console.log('pending move',i,point?'solid':'background',old,'=>',label||'clear');
      stale ||= !!label;
      if(label)await clear(i);
      assert.equal(await acquire(i),old);
      assert.deepEqual(points[i],p);
    }
    await clear(i);
  }
  let retained=false;
  for(const [i,dpr] of [[0,1.75],[1,1],[2,1.75]]){
    const before=await acquire(i);
    const framing=()=>canvases.nth(i).evaluate((c,i)=>{
      const b=c.getBoundingClientRect();
      return {css:[b.width,b.height],pixels:[c.width,c.height],dpr:devicePixelRatio,draws:window.draws[i]};
    },i);
    const first=await framing();
    await changeScale(page,cdp,dpr,i===1?'':'screen');
    await page.waitForFunction(([i,w])=>document.querySelectorAll('canvas')[i].width!==w,[i,first.pixels[0]]);
    await settle();
    const second=await framing();
    assert.deepEqual(first.css,second.css);
    assert.equal(second.dpr,dpr);
    assert.notEqual(first.dpr,dpr);
    assert(second.draws>first.draws);
    assert.notEqual(first.pixels[0]*second.pixels[1],second.pixels[0]*first.pixels[1]);
    const label=await read();
    console.log('DPR-only framing',i,first,second,before,'=>',label||'clear');
    retained ||= !!label;
    await clear(i);
    await acquire(i);
    await clear(i);
  }
  // Acquire on a solid while the mouse is over a handle. This isolates
  // capture from the pointerleave that normally precedes a handle press.
  const grip=page.locator('section').first().locator('[data-handle=tx]');
  await grip.hover();
  await clear(0);
  await acquire(0);
  await page.mouse.down();
  await settle();
  assert(await orbit.evaluate(c=>c.hasPointerCapture(1)));
  assert.equal(await read(),'','handle capture did not clear hover');
  await page.mouse.up();
  await page.mouse.move(1,1);
  await ready();
  const pose=await axes();
  const hit=await acquire(0,true);
  const position=await orbit.boundingBox();
  const x=position.x+position.width*points[0].x,y=position.y+position.height*points[0].y;
  await page.mouse.move(x,y);
  await settle();
  assert.equal(await read(),hit);
  await page.mouse.down();
  await settle();
  assert(await orbit.evaluate(c=>c.hasPointerCapture(1)));
  assert.equal(await read(),'','canvas capture did not clear hover before movement');
  await page.mouse.move(x+1,y);
  await page.mouse.up();
  await settle();
  assert.equal(await read(),'','stale hover after small captured move');
  assert.deepEqual(await axes(),pose);
  assert.equal((await page.locator('output').innerText()).toLowerCase(),hit.slice(7));
  console.log('handle and canvas capture, unchanged axes and release selection verified');
  assert.deepEqual(errors,[]);
  if(stale||retained){
    console.error('HOLD: inspect pending-frame or DPR-only hover invalidation');
    process.exitCode=1;
  }
}finally{
  await browser.close();
  server.close();
}

// Chromium can change devicePixelRatio via CDP without notifying
// resolution queries. Re-evaluate the same screen media type and require
// the browser to deliver a real query transition at unchanged CSS size.
async function changeScale(page,cdp,deviceScaleFactor,media){
  await page.evaluate(()=>{
    const query=matchMedia(`(resolution: ${devicePixelRatio}dppx)`);
    if(!query.matches||!matchMedia('screen').matches)throw Error('invalid initial screen media');
    window.scaleEvents=[];
    query.addEventListener('change',e=>scaleEvents.push([e.isTrusted,e.matches,devicePixelRatio]),{once:true});
  });
  await cdp.send('Emulation.setDeviceMetricsOverride',{...page.viewportSize(),mobile:false,deviceScaleFactor});
  await cdp.send('Emulation.setEmulatedMedia',{media});
  await page.waitForFunction(()=>scaleEvents.length);
  assert.deepEqual(await page.evaluate(()=>scaleEvents),[[true,false,deviceScaleFactor]]);
  assert(await page.evaluate(()=>matchMedia('screen').matches));
}
