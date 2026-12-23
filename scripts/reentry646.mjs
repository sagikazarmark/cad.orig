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
  const ready=()=>page.waitForFunction(()=>document.querySelectorAll('[data-handle=tx]').length===2);
  await ready();
  await settle();
  const mode=process.env.REENTRY_MODE??'all';
  if(mode==='all'||mode==='dimension'){
    const second=page.locator('section').nth(1);
    const width=second.getByRole('button',{name:'Width'});
    await width.evaluate(button=>{
      window.edits=[];
      addEventListener('host-edit-1-17',()=>edits.push('edit'));
      addEventListener('host-error-1',()=>{
        edits.push(button.isConnected?'error':'detached');
        button.click();
      },{once:true});
      button.click();
    });
    await second.locator('canvas').evaluate(c=>c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
    await second.getByRole('alert').waitFor();
    assert.deepEqual(await page.evaluate(()=>edits),['edit','error']);
    await second.getByRole('button',{name:'Retry viewport',exact:true}).click();
    await ready();await settle();
    await width.click();
    assert.deepEqual(await page.evaluate(()=>edits),['edit','error','edit']);
    assert.deepEqual(errors,[]);
    console.log('dimension edit suppressed on error and restored on retry');
    await page.reload();
    await ready();await settle();
  }
  if(['all','frames','duplicate','missing'].includes(mode)){
    const poses=await page.evaluate(async mode=>{
      const views=[...document.querySelectorAll('canvas')];
      const gl=WebGL2RenderingContext.prototype;
      const originals=['drawElements','drawElementsInstanced'].map(k=>[k,gl[k]]);
      const draws=[0,0];
      for(const [name,draw] of originals)gl[name]=function(...args){
        const i=views.indexOf(this.canvas);
        if(i>=0)draws[i]++;
        return draw.apply(this,args);
      };
      const press=(i,key='ArrowRight')=>views[i].dispatchEvent(new KeyboardEvent(
        'keydown',{key,bubbles:true,cancelable:true}));
      const tick=()=>new Promise(requestAnimationFrame);
      const results=[];
      for(const leader of [0,1]){
        draws.fill(0);
        press(leader,'Home');
        await tick();await tick();
        const unit=draws.slice();
        if(unit.some(v=>!v))throw Error('missing GL calibration');
        draws.fill(0);
        const seq=[[],[]];
        const check=step=>{
          for(const [i,frames] of seq.entries()){
            const expected=[Math.PI/4-.48-step*.16,Math.asin(1/Math.sqrt(3))-.85,0,0,0];
            if(draws[i]!==unit[i]*step||frames.length!==step||frames.at(-1).length!==5||
                !expected.every((v,k)=>Math.abs(frames.at(-1)[k]-v)<1e-5))
              throw Error(`producer saw wrong step ${step}, leader ${leader}, view ${i}: ${JSON.stringify(seq)}`);
          }
        };
        let next;
        const onframe=()=>{
          const [i,...pose]=document.title.split(' ').map(Number);
          seq[i].push(pose);
          if(i===leader&&seq[i].length===1){
            // Same JS stack as the first onframe, before the second report.
            press(1-leader);
            next=tick();
          }
        };
        addEventListener('host-frame',onframe);
        try {
          press(leader);
          await tick();
          check(1);
          if(!next)throw Error('missing nested producer');
          await next;
          check(2);
          for(let step=3;step<=12;step++){
            press(step%2);
            await tick();
            if(step===6&&mode==='duplicate')seq[0].push(seq[0].at(-1));
            if(step===6&&mode==='missing')draws[1]-=unit[1];
            check(step);
          }
          await tick();check(12);
          await tick();check(12);
          results.push({seq,unit,draws:draws.slice()});
        } finally {removeEventListener('host-frame',onframe);}
      }
      for(const [name,draw] of originals)gl[name]=draw;
      press(0,'Home');
      await tick();await tick();
      return results;
    },mode);
    console.log('linked Frame.pose and drain',JSON.stringify(poses));
  }
  for(const phase of ['begin','move','restart']){
    if(mode!=='all'&&mode!==phase)continue;
    await page.evaluate(phase=>{
      window.log=[];
      const listener=e=>{
        const kind=e.type.slice(5);
        log.push(kind);
        if(kind===phase)dispatchEvent(new Event('blur'));
        if(phase==='restart'&&kind==='begin'&&log.length===1){
          dispatchEvent(new Event('blur'));
          const target=document.querySelector('[data-handle=ty]');
          const box=target.getBoundingClientRect();
          target.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true,pointerType:'mouse',
            pointerId:1,isPrimary:true,button:0,buttons:1,clientX:box.x+box.width/2,clientY:box.y+box.height/2}));
        }
      };
      const types=['host-begin','host-move','host-cancel','host-end'];
      types.forEach(t=>addEventListener(t,listener));
      window.cleanup=()=>types.forEach(t=>removeEventListener(t,listener));
    },phase);
    const handle=page.locator('[data-handle=tx]').first();
    const box=await handle.boundingBox();
    await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
    await page.mouse.down();
    if(phase==='move')await page.mouse.move(box.x+40,box.y+box.height/2);
    assert.deepEqual(errors,[]);
    assert(!await first.evaluate(c=>c.hasPointerCapture(1)));
    await page.mouse.up();
    await settle();
    const events=await page.evaluate(()=>{cleanup();return log;});
    assert.deepEqual(events,phase==='move'?['begin','move','cancel']:['begin','cancel']);
    console.log('nested blur',events);
  }
  if(mode==='all'||mode==='failure'){
    for(const leader of [0,1])for(const held of ['canvas','handle']){
      await page.reload();
      await ready();await settle();
      const target=page.locator(held==='canvas'?'canvas':'[data-handle=tx]').nth(1);
      const box=await target.boundingBox();
      const x=Math.round(box.x+box.width/2),y=Math.round(box.y+box.height/2);
      await page.mouse.move(x,y);
      await page.mouse.down();
      const state=await page.evaluate(async({leader,x,y})=>{
        const c=[...document.querySelectorAll('canvas')];
        if(!c[1].hasPointerCapture(1))throw Error('missing held press');
        const events=[];
        for(const t of ['host-error-1','host-cancel','host-end','host-move'])
          addEventListener(t,()=>events.push(t));
        addEventListener('host-frame',()=>{
          if(!document.title.startsWith('0 '))return;
          events.push(c[1].hasPointerCapture(1)?'stale capture':'released');
          c[1].dispatchEvent(new PointerEvent('pointerup',{bubbles:true,pointerType:'mouse',
            isPrimary:true,pointerId:1,button:0,buttons:0,clientX:x,clientY:y}));
        },{once:true});
        const change=()=>c[0].dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
        if(leader===0)change();
        document.querySelector('#fail').click();
        // Let the bad appearance reserve first, without advancing the clock
        // to another refresh. A captured handle ignores its own arrow keys.
        if(leader===1){
          for(let i=0;i<20;i++)await Promise.resolve();
          change();
        }
        for(let i=0;i<5;i++)await new Promise(requestAnimationFrame);
        return {events,hits:document.querySelector('output').textContent,
          selected:document.querySelector('#selected').textContent,
          error:document.querySelector('[role=alert]')?.textContent};
      },{leader,x,y});
      await page.mouse.up();
      assert.match(state.error,/invalid scale/);
      assert.equal(state.hits,'0');
      assert.equal(state.selected,'false');
      const failed=held==='handle'?['host-cancel','host-error-1']:['host-error-1'];
      assert.deepEqual(state.events,leader===0?['released',...failed]:[...failed,'released']);
      assert.deepEqual(errors,[]);
      console.log('failed sibling',leader,held,state.events);
    }
    await page.reload();
    await ready();await settle();
  }
  if(!['all','selection'].includes(mode)){
    if(['duplicate','missing'].includes(mode))throw Error('missed injected fault');
    assert(['begin','move','restart','frames','failure','dimension'].includes(mode));
    assert.deepEqual(errors,[]);
  }else{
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
    await first.evaluate(c=>{
      window.routing=[];
      for(const name of ['gotpointercapture','lostpointercapture','pointermove'])
        c.addEventListener(name,e=>{
          if(e.isTrusted&&e.pointerId===1&&(name!=='pointermove'||
              (e.buttons===1&&e.clientX>c.getBoundingClientRect().right)))routing.push(name);
        });
    });
    await page.mouse.move(b.x+40,b.y+40);
    await page.mouse.down();
    await page.mouse.move(b.x+b.width+40,b.y+40);
    await page.mouse.up();
    await settle();
    assert.deepEqual(await page.evaluate(()=>routing),['gotpointercapture','pointermove','lostpointercapture']);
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
    await ready();
    await settle();
    const [restored,rejoined]=await readings();
    assert.equal(restored[1],remaining[1]);
    assert.equal(rejoined[1],remaining[1]);
    assert(rejoined[0]>removed[0]);
    assert.deepEqual(errors,[]);
    console.log(browser.version(),{a,before,left,right,remaining,removed,restored,rejoined});
  }
}finally{await browser.close();server.close();}
