// Offline comparison of deleted WebGL wrappers, with no deferred work in the
// measured application. Keep weak references only, and sample after forced GC.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import {appendFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';

function install(){
  Object.defineProperty(navigator,'gpu',{value:undefined});
  const proto=WebGL2RenderingContext.prototype;
  const objects=[];
  const types=['Texture','Framebuffer','Renderbuffer'];
  for(const type of types){
    const make=proto['create'+type],drop=proto['delete'+type];
    const active=new WeakMap();
    proto['create'+type]=function(...args){
      const object=make.apply(this,args);
      if(object){
        const index=objects.length;
        objects.push({type,ref:new WeakRef(object),deleted:false});
        active.set(object,index);
      }
      return object;
    };
    proto['delete'+type]=function(object){
      const ret=drop.call(this,object);
      if(object){
        if(!active.has(object))throw Error('unmatched '+type);
        objects[active.get(object)].deleted=true;
        active.delete(object);
      }
      return ret;
    };
  }
  window.census=()=>{
    const totals=Object.fromEntries(types.map(t=>[t,{made:0,deleted:0,reachable:0,deletedReachable:0}]));
    for(const {ref,type,deleted} of objects){
      const item=totals[type];
      item.made++;
      if(deleted)item.deleted++;
      if(ref.deref()){
        item.reachable++;
        if(deleted)item.deletedReachable++;
      }
    }
    return totals;
  };
}

async function setup(mode){
  const viewer=mode.startsWith('viewer');
  const views=document.querySelector('.views');
  const sizes=[[793,547],[395,267],[395,267]];
  const frame=()=>new Promise(requestAnimationFrame);
  const until=async check=>{
    for(let i=0;i<180;i++){
      await frame();
      if(check())return;
    }
    throw Error('unsettled: '+check);
  };
  const list=()=>[...views.querySelectorAll('canvas')];
  if(list().length!==3)throw Error('canvas count');
  const ready=()=>!viewer||views.querySelectorAll('[data-handle=tx]').length===3;
  const glOf=c=>c.getContext('webgl2',{antialias:false});
  const adapter=(()=>{
    const gl=glOf(list()[0]);
    const ext=gl.getExtension('WEBGL_debug_renderer_info');
    return gl.getParameter(ext?.UNMASKED_RENDERER_WEBGL??gl.RENDERER);
  })();
  const targets=new WeakMap();
  function resize(c,i,hidden){
    const g=glOf(c);
    c.width=hidden?1:sizes[i][0];
    c.height=hidden?1:sizes[i][1];
    if(mode!=='canvas'){
      const old=targets.get(c);
      if(old){
        g.deleteFramebuffer(old.fb);
        g.deleteTexture(old.tex);
      }
      const tex=g.createTexture();
      g.bindTexture(g.TEXTURE_2D,tex);
      g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MIN_FILTER,g.NEAREST);
      g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MAG_FILTER,g.NEAREST);
      g.texStorage2D(g.TEXTURE_2D,1,g.SRGB8_ALPHA8,c.width,c.height);
      const fb=g.createFramebuffer();
      g.bindFramebuffer(g.READ_FRAMEBUFFER,fb);
      g.framebufferTexture2D(g.READ_FRAMEBUFFER,g.COLOR_ATTACHMENT0,g.TEXTURE_2D,tex,0);
      if(g.checkFramebufferStatus(g.READ_FRAMEBUFFER)!==g.FRAMEBUFFER_COMPLETE)
        throw Error('incomplete read target');
      g.bindTexture(g.TEXTURE_2D,null);
      targets.set(c,{fb,tex});
    }
    g.clear(g.COLOR_BUFFER_BIT|g.DEPTH_BUFFER_BIT);
    if(g.getError()!==g.NO_ERROR)throw Error('WebGL error');
  }
  if(!viewer)list().forEach((c,i)=>resize(c,i,false));
  const initial=list().map(c=>[c.width,c.height]);
  const restored=()=>ready()&&list().length===3&&list().every((c,i)=>
    c.width===initial[i][0]&&c.height===initial[i][1]&&!glOf(c).isContextLost());
  window.drive=async n=>{
    for(let j=0;j<n;j++){
      if(mode!=='viewer-idle'){
        for(const hidden of [true,false]){
          views.style.display=hidden?'none':'';
          if(!viewer)list().forEach((c,i)=>resize(c,i,hidden));
          await until(hidden?()=>list().every(c=>c.width===1&&c.height===1):restored);
        }
      }
      await frame();await frame();
    }
    if(!restored()||document.querySelector('[role=alert]'))throw Error('invalid restore');
  };
  window.replaceViews=async()=>{
    const old=list();
    if(viewer){
      [...document.querySelectorAll('button')].find(b=>b.textContent==='Remount').click();
    }else{
      old.forEach((c,i)=>{
        glOf(c).getExtension('WEBGL_lose_context').loseContext();
        const replacement=document.createElement('canvas');
        c.replaceWith(replacement);
        resize(replacement,i,false);
      });
    }
    await until(()=>old.every(c=>!c.isConnected&&glOf(c).isContextLost())&&restored());
  };
  return {adapter,initial};
}

const [site,out]=process.argv.slice(2);
writeFileSync(out,'',{flag:'wx',mode:0o600});
const server=await serve(site);
try{
  for(const mode of ['canvas','targets','viewer-idle','viewer-restore']){
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try{
      const page=await browser.newPage({viewport:{width:1280,height:840}});
      const errors=[];
      page.on('pageerror',err=>errors.push(String(err)));
      await page.route('**/*',route=>{
        const r=route.request();
        if(r.method()==='GET'&&new URL(r.url()).origin===server.root)return route.continue();
        errors.push('nonlocal request');
        return route.abort();
      });
      if(mode.startsWith('viewer')){
        await page.addInitScript(install);
        await page.goto(server.root);
        await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      }else{
        await page.setContent('<div class="views"><canvas></canvas><canvas></canvas><canvas></canvas></div>');
        await page.evaluate(install);
      }
      const settings=await page.evaluate(setup,mode);
      const cdp=await page.context().newCDPSession(page);
      let prev=-5;
      for(const n of [0,20,60,100,200,'remount']){
        if(n==='remount')await page.evaluate(()=>replaceViews());
        else await page.evaluate(steps=>drive(steps),n-prev);
        prev=n;
        await page.evaluate(async()=>{for(let i=0;i<4;i++)await new Promise(requestAnimationFrame);});
        await cdp.send('HeapProfiler.collectGarbage');
        const heap=await cdp.send('Runtime.getHeapUsage');
        const dom=await cdp.send('Memory.getDOMCounters');
        const totals=await page.evaluate(()=>census());
        const row={mode,n,browser:browser.version(),...settings,heap,dom,totals,errors};
        appendFileSync(out,JSON.stringify(row)+'\n');
        assert.deepEqual(errors,[]);
        if(mode==='targets'&&n!=='remount'){
          for(const kind of ['Texture','Framebuffer']){
            assert.equal(totals[kind].made,3+6*(5+n));
            assert.equal(totals[kind].deleted,6*(5+n));
          }
        }
        if(mode==='viewer-restore'&&n!=='remount')assert(totals.Framebuffer.deleted>=6*(5+n));
        console.log(mode,n,heap.embedderHeapUsedSize,...Object.values(totals).map(t=>t.deletedReachable));
      }
    }finally{await browser.close();}
  }
}finally{server.close();}
