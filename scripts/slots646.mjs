// Separate diagnostic only. Intercept the local JS response to observe the
// interpreter through a WeakRef. Never edit its node table or the built site.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import {appendFileSync,readFileSync,readdirSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';

function install(){
  Object.defineProperty(navigator,'gpu',{configurable:true,value:undefined});
  const retired=new WeakMap();
  const canvases=()=>[...document.querySelectorAll('canvas')];
  const frame=()=>new Promise(requestAnimationFrame);
  const until=async condition=>{
    for(let i=0;i<180;i++){
      if(condition())return;
      await frame();
    }
    throw Error('unsettled mount');
  };
  let generation=0,losses=0;
  const ready=()=>canvases().length===3 &&
    document.querySelectorAll('section [data-handle=tx]').length===3;
  const mount=()=>[...document.querySelectorAll('button')].find(b=>b.textContent==='Remount').click();
  window.step=async ({mode,count})=>{
    for(let i=0;i<count;i++){
      if(mode==='idle'){await frame();continue;}
      const old=canvases();
      if(old.length!==3||!ready())throw Error('missing views');
      if(mode==='cancel'){
        const pending=[];
        Object.defineProperty(navigator,'gpu',{configurable:true,value:{
          requestAdapter:()=>new Promise(resolve=>pending.push(resolve))}});
        mount();
        await until(()=>pending.length===3&&old.every(c=>!c.isConnected));
        Object.defineProperty(navigator,'gpu',{configurable:true,value:undefined});
        const abandoned=canvases();
        if(abandoned.length!==3)throw Error('missing pending mount');
        mount();
        await until(()=>abandoned.every(c=>!c.isConnected));
        pending.splice(0).forEach(resolve=>resolve(null));
      }else mount();
      await until(()=>ready()&&old.every(c=>!c.isConnected&&c.getContext('webgl2').isContextLost()));
      generation++;
      for(const canvas of old)retired.set(canvas,generation);
      losses+=old.length;
      await frame();
    }
    await frame();await frame();
  };
  window.sample=()=>{
    const table=window.interpreterRef.deref().nodes;
    const active=canvases();
    if(!ready()||document.querySelector('[role=alert]')||
       active.some(c=>c.getContext('webgl2').isContextLost()))throw Error('lost active view');
    const gl=active[0].getContext('webgl2'),ext=gl.getExtension('WEBGL_debug_renderer_info');
    const entries=table.filter(node=>node instanceof Node);
    const surfaces=new Set(entries.filter(node=>node instanceof HTMLCanvasElement));
    const detached=[...surfaces].filter(c=>!c.isConnected);
    return {generation,losses,adapter:gl.getParameter(ext?.UNMASKED_RENDERER_WEBGL??gl.RENDERER),
      slots:table.length,detachedNodes:new Set(entries.filter(node=>!node.isConnected)).size,
      live:active.filter(c=>surfaces.has(c)).length,other:detached.filter(c=>!retired.has(c)).length,
      retiredAges:detached.filter(c=>retired.has(c)).map(c=>generation-retired.get(c)).sort((a,b)=>a-b)};
  };
}

const [site,out]=process.argv.slice(2);
const digest=data=>createHash('sha256').update(data).digest('hex');
const files=readdirSync(`${site}/assets`).filter(name=>name.endsWith('.js'));
assert.equal(files.length,1);
const path='/assets/'+files[0];
const original=readFileSync(site+path,'utf8');
const marker='this.nodes=[e],this.stack=[e],this.templates={}';
assert.equal(original.split(marker).length,2,'check the generated interpreter before probing');
const instrumented=original.replace(marker,marker+',window.interpreterRef=new WeakRef(this)');
const hashes={source:digest(original),probe:digest(instrumented)};
writeFileSync(out,'',{flag:'wx',mode:0o600});
const server=await serve(site);
try{
  for(const mode of ['idle','mount','cancel']){
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try{
      const page=await browser.newPage({viewport:{width:1280,height:840}});
      const errors=[];
      page.on('pageerror',e=>errors.push(String(e)));
      await page.route('**/*',route=>{
        const request=route.request(),url=new URL(request.url());
        if(request.method()!=='GET'||url.origin!==server.root){
          errors.push('nonlocal request');
          return route.abort();
        }
        if(url.pathname===path)return route.fulfill({contentType:'text/javascript',body:instrumented});
        return route.continue();
      });
      await page.addInitScript(install);
      await page.goto(server.root);
      await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      const cdp=await page.context().newCDPSession(page);
      let prev=0;
      for(const n of [0,1,2,20,40,100,200,'drain']){
        const drain=n==='drain';
        await page.evaluate(options=>step(options),{mode:drain?'idle':mode,count:drain?60:n-prev});
        await cdp.send('HeapProfiler.collectGarbage');
        const row=await page.evaluate(()=>sample());
        appendFileSync(out,JSON.stringify({browser:browser.version(),...hashes,mode,n,...row,errors})+'\n');
        assert.deepEqual(errors,[]);
        assert.equal(row.generation,mode==='idle'?0:drain?prev:n);
        assert.equal(row.losses,row.generation*3);
        assert.equal(row.live,3);
        console.log(mode,n,row.slots,row.detachedNodes,row.other,row.retiredAges);
        prev=n;
      }
    }finally{await browser.close();}
  }
}finally{server.close();}
