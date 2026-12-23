// Copy next to browser05.mjs in a staged Studio tree. No per-draw hooks.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {appendFileSync,writeFileSync} from 'node:fs';

const [site,output,only]=process.argv.slice(2);
const modes=['empty','unavailable','static','camera','placement'];
assert(!only||modes.includes(only));
writeFileSync(output,'',{flag:'wx'});
const server=await serve(site);
try {
  for(const mode of only?[only]:modes) {
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try {
      const page=await browser.newPage({viewport:{width:1280,height:840}});
      const cdp=await page.context().newCDPSession(page);
      const errors=[];
      page.on('pageerror',err=>errors.push(String(err)));
      await page.route('**/*',route=>{
        const request=route.request();
        if(request.method()!=='GET'||new URL(request.url()).origin!==server.root){
          errors.push(request.url());
          return route.abort();
        }
        return route.continue();
      });
      await page.addInitScript(mode=>{
        Object.defineProperty(navigator,'gpu',{value:undefined});
        if(mode==='unavailable')HTMLCanvasElement.prototype.getContext=()=>null;
        // Keep only the active module's memory, never its previous buffers.
        for(const name of ['instantiateStreaming','instantiate']){
          const instantiate=WebAssembly[name];
          WebAssembly[name]=async(...args)=>{
            const result=await instantiate.apply(WebAssembly,args);
            window.viewerMemory=(result.instance??result).exports.memory;
            return result;
          };
        }
      },mode);
      if(mode!=='empty'){
        await page.goto(server.root);
        if(mode==='unavailable')await page.locator('[role=alert]').first().waitFor();
        else await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      }
      if(mode==='placement'){
        await page.getByRole('button',{name:'View tools',exact:true}).click();
        await page.getByRole('button',{name:'Move +1 mm X',exact:true}).waitFor();
      }
      const drive=count=>page.evaluate(async ({mode,count})=>{
        const frame=()=>new Promise(requestAnimationFrame);
        const button=label=>[...document.querySelectorAll('button')].find(b=>b.textContent===label);
        const pivot=()=>document.querySelector('#position')?.textContent;
        const base=pivot();
        for(let i=0;i<count;i++){
          if(mode==='camera')document.querySelector('canvas').dispatchEvent(
            new KeyboardEvent('keydown',{bubbles:true,key:i%2?'ArrowLeft':'ArrowRight'}));
          if(mode==='placement')button(i%2?'Undo move':'Move +1 mm X').click();
          await frame();
          if(mode==='placement'){
            for(let retry=0;retry<5 && (pivot()===base)!==Boolean(i%2);retry++)await frame();
            if((pivot()===base)!==Boolean(i%2))throw Error(`placement ${i}`);
          }
        }
        await frame();await frame();
        if(mode!=='unavailable' && document.querySelector('[role=alert]'))throw Error('unexpected alert');
        if(mode!=='empty'&&!window.viewerMemory?.buffer.byteLength)throw Error('missing WASM memory');
        return {time:performance.now(),wasm:window.viewerMemory?.buffer.byteLength,
          adapter:document.querySelector('section small')?.title,
          views:document.querySelectorAll('canvas').length,pivot:pivot()};
      },{mode,count});
      await drive(100);
      let prev=0;
      for(const n of [0,100,500,1000,1500,5000]){
        const state=await drive(n-prev);
        prev=n;
        for(const collected of [false,true]){
          if(collected)await cdp.send('HeapProfiler.collectGarbage');
          const heap=await cdp.send('Runtime.getHeapUsage');
          const dom=await cdp.send('Memory.getDOMCounters');
          appendFileSync(output,JSON.stringify({browser:browser.version(),mode,n,collected,state,heap,dom,errors})+'\n');
          assert.deepEqual(errors,[]);
        }
      }
      console.log(mode,'finished');
    } finally {await browser.close();}
  }
} finally {server.close();}
