// Compare the same hide/show cycle with and without moving the text below
// the viewer. Keep only counts; don't retain PerformanceEntry objects.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {appendFileSync,writeFileSync} from 'node:fs';

async function setup(reserve){
  if(!PerformanceObserver.supportedEntryTypes.includes('layout-shift'))throw Error('missing layout shifts');
  const views=document.querySelector('.views');
  const footer=document.querySelector('footer');
  const spacer=document.createElement('div');
  const height=views.getBoundingClientRect().height;
  spacer.style.cssText=`display:none;height:${height}px`;
  views.after(spacer);
  const frame=()=>new Promise(requestAnimationFrame);
  await frame();await frame();
  const top=()=>footer.getBoundingClientRect().top;
  const base=top();
  const canvases=[...views.querySelectorAll('canvas')];
  const sizes=canvases.map(c=>[c.width,c.height]);
  const gl=canvases[0].getContext('webgl2');
  const ext=gl.getExtension('WEBGL_debug_renderer_info');
  const adapter=gl.getParameter(ext?.UNMASKED_RENDERER_WEBGL??gl.RENDERER);
  const proto=WebGL2RenderingContext.prototype;
  const draw=proto.drawElementsInstanced;
  const draws=[0,0,0];
  proto.drawElementsInstanced=function(...args){
    const answer=draw.apply(this,args);
    const i=canvases.indexOf(this.canvas);
    if(i>=0)draws[i]++;
    return answer;
  };
  const until=async condition=>{
    for(let i=0;i<80;i++){
      await frame();
      if(condition())return;
    }
    throw Error('timeout '+condition);
  };
  let live=0,sources=0,hidden=0,restores=0,displacement=0;
  const observer=new PerformanceObserver(list=>{
    for(const entry of list.getEntries()){
      live++;
      sources+=entry.sources.length;
    }
  });
  observer.observe({type:'layout-shift'});
  window.advance=async steps=>{
    for(let i=0;i<steps;i++){
      const before=draws.slice();
      views.style.display='none';
      if(reserve)spacer.style.display='block';
      await until(()=>canvases.every(c=>c.width===1&&c.height===1));
      const shift=Math.abs(top()-base);
      if(reserve?shift>.1:shift<height*.9)throw Error('unexpected footer displacement '+shift);
      displacement=Math.max(displacement,shift);
      hidden++;
      spacer.style.display='none';
      views.style.display='';
      await until(()=>canvases.every((c,j)=>c.isConnected&&draws[j]>before[j]&&
        c.width===sizes[j][0]&&c.height===sizes[j][1]));
      if(Math.abs(top()-base)>.1||document.querySelector('[role=alert]'))throw Error('restore failed');
      restores++;
      await frame();
    }
    await frame();await frame();
    // A new observer requests the browser's own buffered history. Count
    // separately from the live observer, which spans every measured cycle.
    const sample=new PerformanceObserver(()=>{});
    sample.observe({type:'layout-shift',buffered:true});
    const history=sample.takeRecords();
    sample.disconnect();
    return {live,sources,hidden,restores,displacement,draws,buffered:history.length,
      bufferedSources:history.reduce((n,e)=>n+e.sources.length,0)};
  };
  return {sizes,adapter,height,base};
}

const [site,out]=process.argv.slice(2);
writeFileSync(out,'',{flag:'wx',mode:0o600});
const server=await serve(site);
try{
  for(const [trial,reserve] of [false,true,true,false].entries()){
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try{
      const page=await browser.newPage({viewport:{width:1280,height:840}});
      const errors=[];
      page.on('pageerror',err=>errors.push(String(err)));
      await page.route('**/*',route=>{
        const request=route.request();
        if(request.method()==='GET'&&new URL(request.url()).origin===server.root)return route.continue();
        errors.push('nonlocal request');
        return route.abort();
      });
      await page.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
      await page.goto(server.root);
      await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      const settings=await page.evaluate(setup,reserve);
      const cdp=await page.context().newCDPSession(page);
      let prev=0;
      for(const n of [0,5,20,40,60,75,100,150,200]){
        const sample=await page.evaluate(steps=>advance(steps),n-prev);
        prev=n;
        await cdp.send('HeapProfiler.collectGarbage');
        const heap=await cdp.send('Runtime.getHeapUsage');
        const dom=await cdp.send('Memory.getDOMCounters');
        const row={trial,reserve,n,browser:browser.version(),...settings,...sample,heap,dom,errors};
        appendFileSync(out,JSON.stringify(row)+'\n');
        assert.deepEqual(errors,[]);
        assert.equal(sample.hidden,n);
        assert.equal(sample.restores,n);
        assert.equal(sample.draws.length,3);
        assert(sample.draws.every(x=>x>=n));
        console.log(trial,reserve,n,sample.live,sample.buffered,sample.bufferedSources,heap.embedderHeapUsedSize);
      }
    }finally{await browser.close();}
  }
}finally{server.close();}
