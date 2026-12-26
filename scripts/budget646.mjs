// Disposable Studio UI only. Synthetic washer, no saves or exports.
import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';

const server=await serve();
try {
  for(const n of [1,3]){
    const {page,browser,errors}=await session({noGpu:true});
    try {
      await page.route('**/*',route=>{
        const url=new URL(route.request().url());
        if(url.origin!==server.root)return route.abort();
        if(url.pathname==='/favicon.ico')return route.fulfill({status:204});
        return route.continue();
      });
      await page.setViewportSize({width:1600,height:1000});
      await page.addInitScript(()=>localStorage.setItem('studio.display.1',
        JSON.stringify([1.25,true,128,null,false,0,false])));
      await page.goto(server.root+'/customizer/?debug&model=washer'+(n===3?'&multi':''));
      await page.waitForFunction(n=>{
        const engine=JSON.parse(document.querySelector('main')?.dataset.engine||'{}');
        const panels=[...document.querySelectorAll('[data-frame]')];
        return engine.can_export&&panels.length===n&&panels.every(p=>p.dataset.frame&&
          JSON.parse(p.dataset.frame).revision===engine.accepted);
      },n);
      // Exceed the next share even when 4x resolve falls back to one sample.
      // Resize every panel, including the small Top and Front canvases.
      await page.addStyleTag({content:`
        [data-frame] .cad-viewport{width:1920px!important;height:1600px!important}
        #workspace .cad-viewport{width:2304px!important;height:1450px!important}
      `});
      const step=async(phase,count,extra=false,previous=null)=>{
        const cap=Math.floor(128*1024*1024/2/count);
        await page.waitForFunction(({n,draws})=>{
          const panels=[...document.querySelectorAll('[data-frame]')];
          return panels.length===n&&panels.every((el,i)=>{
            const f=JSON.parse(el.dataset.frame||'{}');
            return f.css?.[0]===1920&&f.css[1]===1600&&f.draws>(draws?.[i]??0);
          });
        },{n,draws:previous?.map(f=>f.draws)});
        await page.evaluate(async()=>{
          for(let i=0;i<8;i++)await new Promise(requestAnimationFrame);
        });
        const frames=await page.locator('[data-frame]').evaluateAll(nodes=>nodes.map(el=>{
          const {targetBytes,samples,revision,pixels,draws,requested}=JSON.parse(el.dataset.frame);
          return {targetBytes,samples,revision,pixels,draws,requested};
        }));
        const labels=await page.locator('.cad-viewport canvas').evaluateAll(cs=>
          cs.map(c=>c.getAttribute('aria-label').split('.')[0]));
        assert.deepEqual(labels,['Main view','Top view','Front view'].slice(0,n)
          .concat(extra?['Prepare perspective']:[]));
        const bytes=frames.map(f=>f.targetBytes);
        if(extra){
          const size=await page.locator('#workspace canvas').evaluate(c=>[c.width,c.height]);
          assert(size.every(x=>x>1));
          bytes.push(size[0]*size[1]*8);
        }
        console.log(JSON.stringify({browser:browser.version(),phase,n,frames,labels,bytes,cap}));
        assert.equal(frames.length,n);
        for(const f of frames){
          assert.deepEqual(f.requested,[2400,2000]);
          assert([1,4].includes(f.samples));
          assert.equal(f.targetBytes,f.pixels[0]*f.pixels[1]*(f.samples===4?36:8));
          if(count===n)assert(f.targetBytes>128*1024*1024/2/(n+1),'Design panel lacked pressure');
          else assert(f.targetBytes>=cap*.995,'Design panel missed its reserved share');
        }
        if(extra&&n===3)assert(bytes.at(-1)>=cap*.995,'Prepare missed its reserved share');
        assert(bytes.every(v=>Number.isSafeInteger(v)&&v>0&&v<=cap));
        assert(bytes.reduce((a,b)=>a+b)*2<=128*1024*1024);
        assert.equal(await page.getByRole('alert').filter({hasText:/Retry viewport/}).count(),0);
        assert.deepEqual(errors,[]);
        return frames;
      };
      const start=await step('design',n);
      await page.click('#prepare');
      await page.locator('#bed').waitFor();
      const covered=await step('covered',n+1,false,start);
      assert(covered.every((f,i)=>f.targetBytes<start[i].targetBytes));
      // Populate the unsaved in-memory preview. Discard it on leaving.
      await page.click('#arrange');
      const button=name=>page.locator('#workspace').getByRole('button',{name,exact:true});
      await button('Perspective').click();
      await page.locator('#workspace canvas').waitFor();
      await page.waitForFunction(()=>document.querySelector('#workspace canvas')?.width>1000);
      await step('perspective',n+1,true);
      await button('Bed view').click();
      const bed=await step('bed',n+1);
      page.once('dialog',async dialog=>{
        if(dialog.message()==='Discard unsaved plan changes?')await dialog.accept();
        else await dialog.dismiss();
      });
      await button('← Design').click();
      await page.locator('#workspace').waitFor({state:'detached'});
      const end=await step('restored',n,false,bed);
      const allocation=rows=>rows.map(({draws,...rest})=>rest);
      assert.deepEqual(allocation(start),allocation(end));
    }finally{await browser.close();}
  }
}finally{server.close();}
