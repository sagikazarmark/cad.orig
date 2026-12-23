// Copy next to browser05.mjs in a disposable tree. Pass the built demo root.
import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';
const server=await serve(process.argv[2]);
const {page,browser,errors}=await session({noGpu:true});
try {
  const cdp=await page.context().newCDPSession(page);
  await page.route('**/favicon.ico',route=>route.fulfill({status:204}));
  await page.addInitScript(()=>{
    window.touches=new Set();
    window.ends=[];
    addEventListener('pointerdown',e=>{if(e.pointerType==='touch')touches.add(e.pointerId);},true);
    for(const name of ['pointerup','pointercancel'])addEventListener(name,e=>{
      if(e.pointerType!=='touch')return;
      ends.push([name,e.pointerId,e.isTrusted]);
      touches.delete(e.pointerId);
    },true);
  });
  await cdp.send('Emulation.setTouchEmulationEnabled',{enabled:true,maxTouchPoints:3});
  const send=(type,touchPoints)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints});
  const settle=()=>page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(()=>r())))));
  await page.goto(server.root);
  const main=page.locator('section').first();
  const canvas=main.locator('canvas');
  const axes=()=>main.locator('line[x1="50"][y1="50"]').evaluateAll(lines=>
    lines.map(l=>[l.getAttribute('x2'),l.getAttribute('y2')]));
  const pivot=page.locator('#position');
  const output=page.locator('output');
  await main.locator('[data-handle=tx]').waitFor();
  const p=await pivot.innerText(),s=await output.innerText();
  const first=await canvas.boundingBox();
  const a={id:1,x:Math.round(first.x+55),y:Math.round(first.y+55)};
  console.log(browser.version(),await main.locator('small').getAttribute('title'));
  for(const name of ['canvas','tx','rz']){
    for(const order of ['primary','secondary','cancel']){
      await page.getByRole('button',{name:'Sample',exact:true}).click();
      await settle();
      const b=await main.locator(`[data-handle=${name==='canvas'?'tx':name}]`).boundingBox();
      const second={id:2,x:Math.round(b.x+b.width/2),y:Math.round(b.y+b.height/2)};
      if(name==='canvas')second.x=a.x+100;
      const target=await page.evaluate(({x,y})=>{const el=document.elementFromPoint(x,y);return el.dataset.handle||el.tagName;},second);
      assert.equal(target,name==='canvas'?'CANVAS':name);
      await page.evaluate(()=>{ends.length=0;});
      await send('touchStart',[a]);
      await send('touchStart',[a,second]);
      const ids=await page.evaluate(()=>[...touches]);
      assert.equal(ids.length,2);
      const before=await canvas.screenshot();
      const moved={...second,x:second.x+47,y:second.y+22};
      await send('touchMove',[a,moved]);
      await settle();
      assert(!before.equals(await canvas.screenshot()),'camera unchanged');
      if(order==='cancel'){
        await send('touchCancel',[]);
        assert.deepEqual(await page.evaluate(()=>ends),ids.map(id=>['pointercancel',id,true]));
      }
      else {
        const survivor=order==='primary'?moved:a;
        const [released,remaining]=order==='primary'?ids:ids.toReversed();
        // CDP touchEnd ends every point; omitting one from touchMove does
        // not release it. Dispatch the missing DOM event explicitly.
        await canvas.evaluate((el,{released,order})=>{
          el.dispatchEvent(new PointerEvent('pointerup',{bubbles:true,pointerType:'touch',
            pointerId:released,isPrimary:order==='primary'}));
        },{released,order});
        assert.deepEqual(await page.evaluate(()=>ends),[['pointerup',released,false]]);
        assert.deepEqual(await page.evaluate(()=>[...touches]),[remaining]);
        const orientation=await axes();
        assert.equal(orientation.length,3);
        const middle=await canvas.screenshot();
        await send('touchMove',[{...survivor,x:survivor.x+38}]);
        await settle();
        assert.deepEqual(await page.evaluate(()=>[...touches]),[remaining]);
        assert.notDeepEqual(await axes(),orientation,'survivor failed to orbit');
        assert(!middle.equals(await canvas.screenshot()),'no response to single-contact motion');
        await send('touchEnd',[]);
      }
      await settle();
      assert.equal(await page.evaluate(()=>touches.size),0);
      assert.equal(await pivot.innerText(),p);
      assert.equal(await output.innerText(),s);
      assert.equal(await page.locator('nav button').first().isDisabled(),false);
      console.log(name,order,order==='cancel'?'CDP cancellation passed':'synthetic pointerup and survivor orbit passed');
    }
  }
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
  server.close();
}
