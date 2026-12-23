// Count WebGL object creation and deletion outside the timed workloads.
// No references to resources are retained by the instrumentation.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import {appendFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';

function install(){
  Object.defineProperty(navigator,'gpu',{value:undefined});
  const proto=WebGL2RenderingContext.prototype;
  const totals=window.resources={};
  for(const kind of ['Texture','Framebuffer','Renderbuffer','Buffer','VertexArray',
    'Sampler','Sync','Query','TransformFeedback','Shader','Program']){
    const active=new WeakSet();
    const counters=totals[kind]={made:0,deleted:0,unmatched:0};
    const create=kind==='Sync'?'fenceSync':'create'+kind;
    const remove='delete'+kind;
    const make=proto[create],drop=proto[remove];
    if(!make||!drop)throw Error(kind);
    proto[create]=function(...args){
      const object=make.apply(this,args);
      if(object){active.add(object);counters.made++;}
      return object;
    };
    proto[remove]=function(object){
      const result=drop.call(this,object);
      if(object){
        if(active.delete(object))counters.deleted++;
        else counters.unmatched++;
      }
      return result;
    };
  }
}

const [site,out]=process.argv.slice(2);
writeFileSync(out,'',{flag:'wx',mode:0o600});
const server=await serve(site);
try{
  for(const mode of ['idle','edges','resize','restore','one']){
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try{
      const page=await browser.newPage({viewport:{width:1280,height:840}});
      const cdp=await page.context().newCDPSession(page);
      const errors=[];
      page.on('pageerror',e=>errors.push(String(e)));
      await page.route('**/*',route=>{
        const request=route.request();
        if(request.method()==='GET'&&new URL(request.url()).origin===server.root)return route.continue();
        errors.push('nonlocal request');
        return route.abort();
      });
      await page.addInitScript(install);
      await page.goto(server.root);
      await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      const adapter=await page.evaluate(mode=>{
        const views=document.querySelector('.views');
        const canvases=[...views.querySelectorAll('canvas')];
        const sizes=canvases.map(c=>[c.width,c.height]);
        const frame=()=>new Promise(requestAnimationFrame);
        const until=async test=>{
          for(let i=0;i<60;i++){
            await frame();
            if(test())return;
          }
          throw Error('timeout '+test);
        };
        const restored=()=>canvases.every((c,i)=>c.isConnected&&c.width===sizes[i][0]&&c.height===sizes[i][1]);
        window.cycles=async count=>{
          for(let i=0;i<count;i++){
            if(mode==='restore'||mode==='one'){
              const target=mode==='one'?canvases[0]:views;
              target.style.display='none';
              await until(()=>canvases.every((c,j)=>mode==='one'&&j>0?
                c.width===sizes[j][0]&&c.height===sizes[j][1]:c.width===1&&c.height===1));
              target.style.display=mode==='one'?'block':'';
              await until(restored);
            }else if(mode==='resize'){
              views.style.width='80%';
              await until(()=>canvases.every((c,j)=>c.width>1&&c.width<sizes[j][0]*.9));
              views.style.width='';
              await until(restored);
            }else if(mode==='edges'){
              [...document.querySelectorAll('button')].find(b=>b.textContent==='Edges').click();
            }
            await frame();await frame();
          }
          await until(()=>restored()&&views.querySelectorAll('[data-handle=tx]').length===3);
          if(document.querySelector('[role=alert]')||canvases.some(c=>c.getContext('webgl2').isContextLost()))
            throw Error('context lost');
        };
        return document.querySelector('section small').title;
      },mode);
      assert.match(adapter,/^WebGL2/);
      let prev=-5;
      for(const n of [0,20,60,100,200]){
        await page.evaluate(count=>cycles(count),n-prev);
        prev=n;
        await cdp.send('HeapProfiler.collectGarbage');
        const heap=await cdp.send('Runtime.getHeapUsage');
        const dom=await cdp.send('Memory.getDOMCounters');
        const totals=await page.evaluate(()=>resources);
        appendFileSync(out,JSON.stringify({browser:browser.version(),adapter,mode,n,heap,dom,totals,errors})+'\n');
        assert.deepEqual(errors,[]);
        assert(totals.Framebuffer.made>=3&&totals.Texture.made>=3);
        assert(Object.values(totals).every(t=>!t.unmatched));
        console.log(mode,n,heap.embedderHeapUsedSize,...Object.entries(totals)
          .filter(([,t])=>t.made).map(([k,t])=>`${k}:${t.made-t.deleted}`));
      }
    }finally{await browser.close();}
  }
}finally{server.close();}
