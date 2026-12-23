// Supplement the full-quality comparison on a constrained, emulated display.
// Run beside browser05.mjs against an already-built, unmodified viewer.
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {serve} from './browser05.mjs';

const server=await serve(process.argv[2]);
try {
  for(const dpr of [2.25,3]){
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try {
      const page=await browser.newPage({viewport:{width:1280,height:840},deviceScaleFactor:dpr});
      const errors=[];
      page.on('pageerror',e=>errors.push(String(e)));
      await page.route('**/*',route=>{
        const request=route.request();
        if(request.method()==='GET'&&new URL(request.url()).origin===server.root)return route.continue();
        errors.push('nonlocal request');
        return route.abort();
      });
      await page.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
      const button=name=>page.getByRole('button',{name,exact:true});
      await page.goto(server.root);
      await page.waitForFunction(()=>document.querySelectorAll('[data-handle=tx]').length===3);
      await button('Compare').click();
      await page.waitForFunction(()=>document.querySelectorAll('small[data-submissions]').length===2&&
        [...document.querySelectorAll('small[data-submissions]')].every(el=>+el.dataset.submissions>0));
      const panel=page.locator('section').last();
      let first;
      for(const [preset,scale,aa] of [['High',1.25,true],['Fast',.65,false],
        ['Scale only',1.25,false],['AA only',1,true],['High',1.25,true]]){
        if(first){
          const before=Number(await panel.locator('small').getAttribute('data-submissions'));
          await button(preset).click();
          await page.waitForFunction(n=>+document.querySelectorAll('small[data-submissions]')[1].dataset.submissions>n,before);
        }
        const row=await panel.evaluate(el=>{
          const c=el.querySelector('canvas'),box=c.getBoundingClientRect();
          const gl=c.getContext('webgl2');
          const ext=gl.getExtension('WEBGL_debug_renderer_info');
          return {dpr:devicePixelRatio,css:[box.width,box.height],pixels:[c.width,c.height],
            adapter:gl.getParameter(ext?.UNMASKED_RENDERER_WEBGL??gl.RENDERER),
            label:c.getAttribute('aria-label'),report:el.querySelector('small').textContent};
        });
        assert.equal(row.dpr,dpr);
        assert.equal(row.label.split('.')[0],`Comparison: ${preset}`);
        const match=row.report.match(/(\d+)×(\d+) · ([14])× AA · (\d+\.\d) MiB/);
        assert(match,row.report);
        assert.deepEqual(row.pixels,[+match[1],+match[2]]);
        const samples=+match[3],bpp=samples===4?36:8;
        if(!aa)assert.equal(samples,1);
        const requested=row.css.map(side=>Math.round(side*scale*dpr));
        const limit=Math.min(aa?6000000:4000000,Math.floor(80*1024*1024/bpp));
        const ratio=Math.min(1,Math.sqrt(limit/(requested[0]*requested[1])));
        const expected=requested.map(side=>Math.floor(side*ratio));
        const bytes=row.pixels[0]*row.pixels[1]*bpp;
        console.log(JSON.stringify({browser:browser.version(),preset,requested,expected,bytes,samples,...row}));
        assert.deepEqual(row.pixels,expected);
        assert(bytes<=80*1024*1024&&Math.abs(+match[4]-bytes/1048576)<=.050001);
        if(preset==='High'){
          if(samples===4)assert(ratio<1,'fixture did not reach allocation limit');
          else console.log('HOLD: no 4x resolve on this adapter');
          if(first)assert.deepEqual(row.pixels,first);
          first=row.pixels;
        }
      }
      assert.equal(await page.getByRole('alert').count(),0);
      assert.deepEqual(errors,[]);
    } finally {await browser.close();}
  }
} finally {server.close();}
