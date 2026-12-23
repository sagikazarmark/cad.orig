// Isolate display restoration from keyboard motion in the hour workload.
// Run in a disposable tree next to browser05.mjs. No per-draw instrumentation.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import {writeFileSync,appendFileSync} from 'node:fs';
import assert from 'node:assert/strict';

const [site,output]=process.argv.slice(2);
writeFileSync(output,'',{flag:'wx'});
const server=await serve(site);
try {
  for(const mode of ['idle','keys','canvas','gl','restore','edges']){
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try {
      const page=await browser.newPage({viewport:{width:1280,height:840}});
      const cdp=await page.context().newCDPSession(page);
      const errors=[];
      page.on('pageerror',e=>errors.push(String(e)));
      const plain=['canvas','gl'].includes(mode);
      await page.route('**/*',route=>{
        const request=route.request();
        if(request.method()==='GET' && new URL(request.url()).origin===server.root)
          return route.continue();
        errors.push('nonlocal request');
        return route.abort();
      });
      await page.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
      if(plain){
        await page.setContent('<div class="views"><canvas></canvas><canvas></canvas><canvas></canvas></div>');
      }else{
        await page.goto(server.root);
        await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      }
      const adapter=await page.evaluate(mode=>{
        const canvases=[...document.querySelectorAll('canvas')];
        const views=document.querySelector('.views');
        const plain=['canvas','gl'].includes(mode);
        const sizes=plain?[[793,547],[395,267],[395,267]]:canvases.map(c=>[c.width,c.height]);
        const frame=()=>new Promise(requestAnimationFrame);
        const resize=hidden=>canvases.forEach((c,i)=>{
          c.width=hidden?1:sizes[i][0];
          c.height=hidden?1:sizes[i][1];
          if(mode==='gl'){
            const gl=c.getContext('webgl2');
            gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
          }
        });
        if(plain)resize(false);
        const wait=async hidden=>{
          for(let n=0;n<40;n++){
            await frame();
            if(canvases.every((c,i)=>c.width===(hidden?1:sizes[i][0])&&
              c.height===(hidden?1:sizes[i][1])))return;
          }
          throw Error('canvas resize timeout');
        };
        window.cycle=async()=>{
          if(plain||mode==='restore'){
            views.style.display='none';
            if(plain)resize(true);
            await wait(true);
            views.style.display='';
            if(plain)resize(false);
            await wait(false);
          }else if(mode==='keys'){
            for(let i=0;i<8;i++){
              canvases[0].dispatchEvent(new KeyboardEvent('keydown',{bubbles:true,key:'ArrowRight'}));
              await frame();
            }
          }else if(mode==='edges'){
            [...document.querySelectorAll('button')].find(b=>b.textContent==='Edges').click();
          }
          await frame();await frame();
          if(document.querySelector('[role=alert]')||canvases.some(c=>!c.isConnected))
            throw Error('unexpected error or remount');
        };
        if(mode==='canvas')return 'no context';
        const gl=canvases[0].getContext('webgl2');
        const ext=gl.getExtension('WEBGL_debug_renderer_info');
        return gl.getParameter(ext?.UNMASKED_RENDERER_WEBGL??gl.RENDERER);
      },mode);
      for(let i=-5;i<=60;i++){
        if(i!==0)await page.evaluate(()=>window.cycle());
        if(i<0)continue;
        await cdp.send('HeapProfiler.collectGarbage');
        const heap=await cdp.send('Runtime.getHeapUsage');
        const dom=await cdp.send('Memory.getDOMCounters');
        appendFileSync(output,JSON.stringify({browser:browser.version(),adapter,mode,i,heap,dom,errors})+'\n');
        assert.deepEqual(errors,[]);
      }
      console.log(mode,adapter);
    } finally {await browser.close();}
  }
} finally {server.close();}
