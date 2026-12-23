// Supplemental keyboard check against the compiled Lab, outside benchmark runs.
import {serve,session,ready,frames,diagnostics} from './browser05.mjs';
import assert from 'node:assert/strict';

const server=await serve();
try {
  const {page,browser,errors}=await session({noGpu:true});
  try {
    await page.route('**/*',route=>{
      const request=route.request(),url=new URL(request.url());
      if(url.origin!==server.root||request.method()!=='GET')return route.abort();
      if(url.pathname==='/favicon.ico')return route.fulfill({status:204});
      return route.continue();
    });
    await page.goto(server.root+'/auto/?bench&gauges');
    await ready(page);
    const [{revision,pose,triangles}]=await frames(page);
    const zero='Pose { yaw: 0.0, pitch: 0.0, pan: [0.0, 0.0], zoom: 0.0 }';
    assert.equal(pose,zero);
    assert.equal(triangles,111616);
    const canvas=page.locator('section canvas');
    const reset=page.getByRole('button',{name:'Reset',exact:true});
    const after=async n=>{
      await page.waitForFunction(n=>JSON.parse(document.querySelector('section').dataset.frame).frames>n,n);
      const [frame]=await frames(page);
      assert.equal(frame.revision,revision);
      assert.equal(frame.triangles,triangles);
      return frame;
    };
    const trials=[];
    for(const key of ['Home','Enter','Space']){
      for(const change of ['ArrowRight','ArrowDown','Shift+ArrowUp','=']){
        const [before]=await frames(page);
        await canvas.press(change);
        const moved=await after(before.frames);
        assert.notEqual(moved.pose,before.pose);
      }
      const [moved]=await frames(page);
      const target=key==='Home'?canvas:reset;
      await target.focus();
      assert(await target.evaluate(el=>el===document.activeElement));
      await page.keyboard.press(key);
      const restored=await after(moved.frames);
      assert.equal(restored.pose,zero);
      trials.push({key,from:moved.pose,to:restored.pose,frames:restored.frames});
    }
    assert.deepEqual(errors,[]);
    console.log(JSON.stringify({browser:browser.version(),device:await diagnostics(page),
      revision,triangles,pose,trials}));
  }finally{await browser.close();}
}finally{server.close();}
