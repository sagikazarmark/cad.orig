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
    addEventListener('pointerdown',e=>{if(e.pointerType==='touch')touches.add(e.pointerId);},true);
    for(const name of ['pointerup','pointercancel'])addEventListener(name,e=>touches.delete(e.pointerId),true);
  });
  await cdp.send('Emulation.setTouchEmulationEnabled',{enabled:true,maxTouchPoints:3});
  const send=(type,touchPoints)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints});
  const settle=()=>page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(()=>r())))));
  await page.goto(server.root);
  const main=page.locator('section').first();
  const canvas=main.locator('canvas');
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
      await send('touchStart',[a]);
      await send('touchStart',[a,second]);
      assert.equal(await page.evaluate(()=>touches.size),2);
      const before=await canvas.screenshot();
      const moved={...second,x:second.x+47,y:second.y+22};
      await send('touchMove',[a,moved]);
      await settle();
      assert(!before.equals(await canvas.screenshot()),'camera unchanged');
      if(order==='cancel')await send('touchCancel',[]);
      else {
        const survivor=order==='primary'?moved:a;
        await send('touchMove',[survivor]);
        console.log('contacts after reducing input',await page.evaluate(()=>touches.size));
        const middle=await canvas.screenshot();
        await send('touchMove',[{...survivor,x:survivor.x+38}]);
        await settle();
        assert(!middle.equals(await canvas.screenshot()),'no response to single-contact motion');
        await send('touchEnd',[]);
      }
      await settle();
      assert.equal(await page.evaluate(()=>touches.size),0);
      assert.equal(await pivot.innerText(),p);
      assert.equal(await output.innerText(),s);
      assert.equal(await page.locator('nav button').first().isDisabled(),false);
      console.log(name,order,'passed');
    }
  }
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
  server.close();
}
