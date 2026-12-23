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
  if(mode==='all'||mode==='retire'){
    const retired=await page.evaluate(async()=>{
      const request=window.requestAnimationFrame.bind(window);
      const cancel=window.cancelAnimationFrame.bind(window);
      const tick=()=>new Promise(request);
      const ids=[],cancelled=[],reports=[],pending=new Map();
      let next=1000000;
      const report=()=>reports.push(document.title);
      addEventListener('host-frame',report);
      window.requestAnimationFrame=f=>{ids.push(++next);pending.set(next,f);return next;};
      window.cancelAnimationFrame=id=>{
        if(pending.delete(id))cancelled.push(id);
        else cancel(id);
      };
      try{
        const c=document.querySelector('canvas');
        c.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
        await tick();
        document.querySelector('#both').click();
        for(let i=0;i<5;i++)await tick();
        for(const f of [...pending.values()])f(performance.now());
        return {ids,cancelled,reports,views:document.querySelectorAll('canvas').length};
      }finally{
        window.requestAnimationFrame=request;
        window.cancelAnimationFrame=cancel;
        removeEventListener('host-frame',report);
      }
    });
    assert.deepEqual(retired,{ids:[1000001],cancelled:[1000001],reports:[],views:0});
    await page.locator('#both').click();
    await ready();await settle();
    const before=await readings();
    assert.deepEqual(before.map(r=>r[1]),[before[0][1],before[0][1]]);
    assert(Math.abs(before[0][1]-(Math.PI/4-.48-.16))<1e-5);
    const fresh=await first.evaluate(async c=>{
      const request=window.requestAnimationFrame.bind(window);
      const tick=()=>new Promise(request);
      const ids=[],reports=[];
      const report=()=>reports.push(document.title);
      addEventListener('host-frame',report);
      window.requestAnimationFrame=f=>{
        const id=request(f);
        ids.push(id);
        return id;
      };
      try{
        c.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
        for(let i=0;i<5;i++)await tick();
        return {batches:ids.length,reports};
      }finally{
        window.requestAnimationFrame=request;
        removeEventListener('host-frame',report);
      }
    });
    assert.equal(fresh.batches,1);
    assert.deepEqual(fresh.reports.map(s=>s[0]).sort(),['0','1']);
    const after=await readings();
    for(const [i,[count,yaw]] of after.entries()){
      assert.equal(count,before[i][0]+1);
      assert(Math.abs(yaw-before[i][1]+.16)<1e-5);
    }
    console.log('last owner cancelled',JSON.stringify({retired,fresh}));
    await page.reload();await ready();await settle();
  }
  if(mode==='all'||mode==='blur-hover'){
    const handle=page.locator('[data-handle=tx]').first();
    await handle.hover();
    await first.evaluate(c=>{
      window.hoverEvents=[];
      for(const type of ['host-hover-0-true','host-hover-0-false','host-begin','host-cancel'])
        addEventListener(type,()=>hoverEvents.push(type));
      addEventListener('host-begin',()=>{
        hoverEvents.push(c.hasPointerCapture(1));
        dispatchEvent(new Event('blur'));
      },{once:true});
      const b=c.getBoundingClientRect();
      c.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse',
        clientX:b.x+b.width/2,clientY:b.y+b.height/2}));
    });
    await settle();
    assert.deepEqual(await page.evaluate(()=>hoverEvents),['host-hover-0-true']);
    await page.mouse.down();
    const state=await first.evaluate(c=>({events:hoverEvents,captured:c.hasPointerCapture(1)}));
    await page.mouse.up();
    assert.deepEqual(state,{events:['host-hover-0-true','host-begin',true,'host-cancel','host-hover-0-false'],
      captured:false},'synchronous blur retained hover');
    console.log('blur cleared hover',JSON.stringify(state));
    await page.reload();await ready();await settle();
  }
  if(['all','limits','gain','collapse','rotation'].includes(mode)){
    const cdp=await page.context().newCDPSession(page);
    await cdp.send('Emulation.setTouchEmulationEnabled',{enabled:true,maxTouchPoints:2});
    const touch=(type,touchPoints)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints});
    const pair=(span,dy=0)=>[1,2].map(id=>({
      id,x:140+(id===1?-1:1)*span/2,y:80+dy
    }));
    const pose=async()=>{
      await settle();
      const poses=await page.evaluate(()=>window.poses);
      assert.equal(poses.length,2);
      assert.equal(await page.getByRole('alert').count(),0);
      assert.deepEqual(poses[0],poses[1]);
      return poses[0];
    };
    const begin=async zoom=>{
      await page.reload();await ready();await settle();
      await first.evaluate(c=>{
        window.poses=[];window.contacts=[];window.reports=[0,0];
        addEventListener('host-frame',()=>{
          const [i,...p]=document.title.split(' ').map(Number);
          poses[i]=p;
          reports[i]++;
        });
        c.addEventListener('pointerdown',e=>contacts.push(e.pointerId));
        c.dispatchEvent(new KeyboardEvent('keydown',{key:'Home',bubbles:true}));
      });
      if(zoom)await first.dispatchEvent('wheel',{deltaY:-1000*zoom});
      assert(Math.abs((await pose())[2]-zoom)<1e-5);
      await touch('touchStart',pair(100).slice(0,1));
      await touch('touchStart',pair(100));
      assert(await first.evaluate(c=>contacts.length===2&&contacts.every(id=>c.hasPointerCapture(id))));
    };
    const widen=async()=>{
      await first.evaluate(c=>c.closest('section').style.width='541px');
      await settle();
      assert.equal((await first.boundingBox()).width,541);
    };
    if(mode==='all'||mode==='limits'){
      for(const zoom of [2.8,-2.8])for(const resize of [false,true]){
        await begin(zoom);
        await touch('touchMove',pair(zoom>0?200:50));
        assert.equal((await pose())[2],Math.sign(zoom)*3);
        if(resize)await widen();
        await touch('touchMove',pair(100));
        const restored=await pose();
        assert(Math.abs(restored[2]-zoom)<1e-5,`zoom limit round trip: ${zoom} -> ${restored[2]}`);
        await touch('touchCancel',[]);
        console.log('zoom limit round trip',zoom,resize,restored);
      }
    }
    if(mode==='all'||mode==='rotation'){
      for(const zoom of [2.8,-2.8])for(const resize of [false,true]){
        await begin(zoom);
        await touch('touchMove',pair(zoom>0?200:50));
        const clamped=await pose();
        assert.equal(clamped[2],Math.sign(zoom)*3);
        await page.locator('canvas').last().dispatchEvent('keydown',{key:'ArrowRight'});
        const linked=await pose();
        assert(Math.abs(linked[0]-clamped[0]+.16)<1e-5);
        if(resize){
          await first.evaluate(c=>c.closest('section').style.height='180px');
          await settle();
          assert.equal((await first.boundingBox()).height,180);
        }
        await touch('touchMove',pair(100));
        const after=await pose();
        assert.equal(after[0],linked[0]);
        assert(Math.abs(after[2]-zoom)<1e-5,`linked rotation round trip: ${zoom} -> ${after[2]}`);
        await touch('touchCancel',[]);
        console.log('linked rotation round trip',zoom,resize,after);
      }
    }
    if(mode==='all'||mode==='gain'){
      for(const resize of [false,true]){
        await begin(0);
        await touch('touchMove',pair(200));
        const before=await pose();
        assert(Math.abs(Math.exp(before[2])-2)<1e-5);
        if(resize)await widen();
        await touch('touchMove',pair(200,20));
        const after=await pose();
        const px=(after[4]-before[4])*320*Math.exp(after[2])/1.07;
        assert(Math.abs(px-20)<.01,`pan gain: expected 20 px, got ${px}`);
        await touch('touchCancel',[]);
        console.log('pan gain',resize,px);
      }
    }
    if(mode==='all'||mode==='collapse'){
      for(const side of ['width','height']){
        await begin(0);
        await touch('touchMove',pair(200));
        const before=await pose();
        assert(Math.abs(Math.exp(before[2])-2)<1e-5);
        const held=await first.evaluate((c,side)=>{
          if(!contacts.every(id=>c.hasPointerCapture(id)))throw Error('capture lost before collapse');
          c.style[side]='0px';
          if(c.getBoundingClientRect()[side]!==0)throw Error('collapse failed');
          c.dispatchEvent(new PointerEvent('pointermove',{pointerId:contacts[1],bubbles:true,
            pointerType:'touch',buttons:1,clientX:260,clientY:80}));
          return contacts.map(id=>c.hasPointerCapture(id));
        },side);
        assert.deepEqual(held,[false,false],`collapse retained capture: ${side}`);
        await page.waitForFunction(()=>document.querySelector('canvas').width===1);
        const n=await first.evaluate((c,side)=>{
          c.style[side]='100%';
          return reports[0];
        },side);
        await page.waitForFunction(n=>reports[0]>n,n);
        assert.deepEqual(await pose(),before);
        await touch('touchCancel',[]);
        console.log('collapsed capture',side,held);
      }
    }
    await cdp.send('Emulation.setTouchEmulationEnabled',{enabled:false});
    await page.reload();await ready();await settle();
  }
  if(mode==='all'||mode==='identity'){
    const panel=page.locator('section').first();
    const width=panel.getByRole('button',{name:'Width'});
    const depth=panel.getByRole('button',{name:'Depth'});
    const box=await width.boundingBox();
    await page.evaluate(()=>{
      window.edits=[];
      for(const id of [17,18])addEventListener('host-edit-0-'+id,()=>edits.push(id));
    });
    await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
    await page.mouse.down();
    await page.evaluate(()=>document.querySelector('#remove').click());
    await width.waitFor({state:'detached'});
    assert.equal((await depth.boundingBox()).y,box.y);
    await page.mouse.up();
    assert.deepEqual(await page.evaluate(()=>edits),[]);
    await depth.click();
    assert.deepEqual(await page.evaluate(()=>edits),[18]);
    console.log('removed dimension did not redirect a held press');
    await page.reload();await ready();await settle();
  }
  if(mode==='all'||mode==='markers'){
    const marks=page.locator('[data-marker=Measured]');
    assert.equal(await marks.count(),2);
    await page.locator('#clip').click();
    await settle();
    assert.equal(await marks.count(),0);
    assert.equal(await page.locator('[data-handle=tx]').count(),2);
    await page.locator('#clip').click();
    await settle();
    assert.equal(await marks.count(),2);
    console.log('marker clipping and restoration passed');
  }
  if(mode==='all'||mode==='pinch'||mode==='resize'){
    const cdp=await page.context().newCDPSession(page);
    const touch=(type,touchPoints)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints});
    await cdp.send('Emulation.setTouchEmulationEnabled',{enabled:true,maxTouchPoints:2});
    const rect=await first.boundingBox();
    const a={id:1,x:Math.round(rect.x+35),y:Math.round(rect.y+50)};
    const b={id:2,x:a.x+90,y:a.y};
    await touch('touchStart',[a]);await touch('touchStart',[a,b]);
    b.x+=30;
    await touch('touchMove',[a,b]);await settle();
    const pose=()=>page.evaluate(()=>document.title.split(' ').slice(1).map(Number));
    const pinched=await pose();
    assert(pinched[2]>.1);
    for(const key of ['ArrowRight','Home']){
      await page.locator('canvas').last().dispatchEvent('keydown',{key});
      await settle();
      const before=await pose();
      if(key==='ArrowRight')assert(Math.abs(before[0]-pinched[0]+.16)<1e-5);
      else assert.deepEqual(before.slice(2),[0,0,0]);
      b.x+=20;
      await touch('touchMove',[a,b]);await settle();
      const after=await pose();
      assert.deepEqual(after.slice(0,2),before.slice(0,2));
      assert(Math.abs(after[2]-before[2]-Math.log((b.x-a.x)/(b.x-20-a.x)))<1e-4);
      console.log('linked pinch',key,before,after);
    }
    if(mode!=='pinch'){
      a.y+=40;b.y+=40;
      await touch('touchMove',[a,b]);await settle();
      const before=await pose();
      assert(before[4]>.05);
      await first.evaluate(c=>c.closest('section').style.height='180px');
      await settle();
      const resized=await first.boundingBox();
      assert(resized.height<rect.height*.75);
      b.x+=12;
      await touch('touchMove',[a,b]);await settle();
      const after=await pose();
      assert(after[2]>before[2]);
      assert(Math.abs(after[4]-before[4])<1e-5,`pinch after resize: ${before} -> ${after}`);
      console.log('pinch after resize',rect.height,resized.height,before,after);
    }
    await touch('touchCancel',[]);
    await cdp.send('Emulation.setTouchEmulationEnabled',{enabled:false});
    await page.reload();await ready();await settle();
  }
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
        let next,firstReport;
        const onframe=()=>{
          const [i,...pose]=document.title.split(' ').map(Number);
          firstReport??={view:i,draws:draws.slice()};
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
          if(firstReport.view!==leader||draws.some((_,i)=>firstReport.draws[i]!==unit[i]))
            throw Error('reports preceded linked submission or leader '+JSON.stringify(firstReport));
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
          results.push({seq,unit,firstReport,draws:draws.slice()});
        } finally {removeEventListener('host-frame',onframe);}
      }
      for(const [name,draw] of originals)gl[name]=draw;
      press(0,'Home');
      await tick();await tick();
      return results;
    },mode);
    console.log('linked Frame.pose and drain',JSON.stringify(poses));
  }
  for(const [phase,restart] of [['begin'],['move'],['restart',0],['restart',1],['restart',2],['restart',3]]){
    if(mode!=='all'&&mode!==phase)continue;
    const baseline=await readings();
    await page.evaluate(({phase,restart})=>{
      window.log=[];
      const canvases=[...document.querySelectorAll('canvas')];
      const captured=()=>canvases.map(c=>c.hasPointerCapture(1));
      const listener=e=>{
        const kind=e.type.slice(5);
        log.push(kind);
        const nested=phase==='restart'&&kind==='begin'&&log.length===1;
        if(kind===phase||nested){
          log.push(captured());
          dispatchEvent(new Event('blur'));
          log.push('returned',captured());
        }
        if(nested){
          const target=document.querySelectorAll(restart<2?'[data-handle=ty]':'canvas')[restart%2];
          const box=target.getBoundingClientRect();
          target.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true,pointerType:'mouse',
            pointerId:1,isPrimary:true,button:0,buttons:1,clientX:box.x+box.width/2,clientY:box.y+box.height/2}));
          log.push(captured());
        }
      };
      const types=['host-begin','host-move','host-cancel','host-end',
        'host-select-0-true','host-select-1-true','host-select-0-false','host-select-1-false'];
      types.forEach(t=>addEventListener(t,listener));
      window.cleanup=()=>types.forEach(t=>removeEventListener(t,listener));
    },{phase,restart});
    const handle=page.locator('[data-handle=tx]').first();
    const box=await handle.boundingBox();
    await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
    await page.mouse.down();
    if(phase==='move')await page.mouse.move(box.x+40,box.y+box.height/2);
    assert.deepEqual(errors,[]);
    assert(await page.locator('canvas').evaluateAll(cs=>cs.every(c=>!c.hasPointerCapture(1))));
    await page.mouse.up();
    await settle();
    const events=await page.evaluate(()=>{cleanup();return log;});
    assert.deepEqual(events,['begin',...(phase==='move'?['move']:[]),[true,false],'returned',[false,false],
      ...(phase==='restart'?[[false,false]]:[]),'cancel']);
    assert.deepEqual(await readings(),baseline);
    if(phase==='restart'){
      const target=page.locator(restart<2?'[data-handle=ty]':'canvas').nth(restart%2);
      const rect=await target.boundingBox();
      await page.mouse.move(rect.x+rect.width/2,rect.y+rect.height/2);
      await page.mouse.down();
      assert(await page.locator('canvas').nth(restart%2).evaluate(c=>c.hasPointerCapture(1)));
      await page.evaluate(()=>dispatchEvent(new Event('blur')));
      await page.mouse.up();
      await settle();
    }
    console.log('nested blur',restart,events);
  }
  if(mode==='all'||mode==='failure'){
    for(const leader of [0,1])for(const held of ['canvas','handle']){
      await page.reload();
      await ready();await settle();
      if(leader===1){
        const c=await first.boundingBox();
        await page.mouse.click(c.x+c.width/2,c.y+c.height/2);
        await settle();
        assert.equal(await page.locator('#selected').innerText(),'true');
      }
      await page.evaluate(()=>{
        window.selections=[];
        for(const view of [0,1])for(const hit of [true,false]){
          const name=`host-select-${view}-${hit}`;
          addEventListener(name,()=>selections.push(name));
        }
      });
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
        return {events,selections,hits:document.querySelector('output').textContent,
          selected:document.querySelector('#selected').textContent,
          error:document.querySelector('[role=alert]')?.textContent};
      },{leader,x,y});
      await page.mouse.up();
      await settle();
      assert.match(state.error,/invalid scale/);
      assert.equal(state.hits,String(leader));
      assert.equal(state.selected,String(leader===1));
      assert.deepEqual(state.selections,[]);
      assert.deepEqual(await page.evaluate(()=>selections),[]);
      assert.equal(await page.locator('#selected').innerText(),state.selected);
      assert.equal(await page.locator('output').innerText(),state.hits);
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
    assert(['begin','move','restart','frames','failure','dimension','identity','markers','pinch','resize',
      'limits','gain','collapse','rotation','retire','blur-hover'].includes(mode));
    assert.deepEqual(errors,[]);
  }else{
    await page.evaluate(()=>{
      window.blurs=0;
      window.atSelection=[];
      addEventListener('host-select-0-true',()=>atSelection.push(document.querySelector('canvas').hasPointerCapture(1)));
      addEventListener('blur',e=>{if(!e.isTrusted)blurs++;});
    });
    const b=await first.boundingBox();
    await page.mouse.click(b.x+b.width/2,b.y+b.height/2);
    await settle();
    assert.deepEqual(errors,[]);
    assert.equal(await page.locator('output').innerText(),'1');
    assert.equal(await page.locator('#selected').innerText(),'true');
    assert.deepEqual(await page.evaluate(()=>atSelection),[false]);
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
