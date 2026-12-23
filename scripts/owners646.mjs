// Standalone diagnostic, outside the timed runs. Only synthetic viewer data.
// Retain aggregate counts and shallow sizes, never snapshots or JS strings.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import {appendFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';

async function census(cdp){
  const chunks=[];
  const consume=({chunk})=>chunks.push(chunk);
  cdp.on('HeapProfiler.addHeapSnapshotChunk',consume);
  try{
    await cdp.send('HeapProfiler.takeHeapSnapshot',{reportProgress:false,exposeInternals:true});
  }finally{
    cdp.off('HeapProfiler.addHeapSnapshotChunk',consume);
  }
  const {snapshot:{meta},nodes,strings}=JSON.parse(chunks.join(''));
  const column=name=>{
    const i=meta.node_fields.indexOf(name);
    assert(i>=0,name);
    return i;
  };
  const kind=column('type'),label=column('name'),size=column('self_size'),state=column('detachedness');
  const counts=new Map();
  for(let i=0;i<nodes.length;i+=meta.node_fields.length){
    const type=meta.node_types[kind][nodes[i+kind]];
    const name=strings[nodes[i+label]];
    // Restrict recorded names to browser class names and static JS types.
    const category=['native','object'].includes(type)&&/^[A-Za-z][A-Za-z0-9_:]{0,62}$/.test(name)
      ?`${type}:${name}`:type;
    const key=(nodes[i+state]===2?'detached:':'')+category;
    const total=counts.get(key)??{n:0,bytes:0};
    total.n++;total.bytes+=nodes[i+size];
    counts.set(key,total);
  }
  return Object.fromEntries([...counts].sort(([a],[b])=>a.localeCompare(b)));
}

const [site,out]=process.argv.slice(2);
writeFileSync(out,'',{flag:'wx',mode:0o600});
const server=await serve(site);
try{
  for(const mode of ['idle','reload','tools','restore','mount','cancel']){
    const browser=await chromium.launch({executablePath:process.env.CHROME,
      args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
    try{
      const page=await browser.newPage({viewport:{width:1280,height:840}});
      const cdp=await page.context().newCDPSession(page);
      const errors=[];
      let navigations=0,clears=0;
      page.on('pageerror',e=>errors.push(String(e)));
      page.on('framenavigated',frame=>{if(frame===page.mainFrame())navigations++;});
      cdp.on('Runtime.executionContextsCleared',()=>clears++);
      await cdp.send('Runtime.enable');
      await page.route('**/*',route=>{
        const request=route.request();
        if(request.method()==='GET'&&new URL(request.url()).origin===server.root)return route.continue();
        errors.push('nonlocal request');
        return route.abort();
      });
      await page.addInitScript(()=>Object.defineProperty(navigator,'gpu',{configurable:true,value:undefined}));
      const ready=()=>page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      await page.goto(server.root);
      await ready();
      if(mode==='reload'){await page.reload();await ready();}
      const get=async()=>({dom:await cdp.send('Memory.getDOMCounters'),heap:await cdp.send('Runtime.getHeapUsage')});
      const first=await get();
      await cdp.send('HeapProfiler.enable');
      let previous=0;
      for(const n of [0,20,100,200]){
        const state=await page.evaluate(async({mode,steps})=>{
          const frame=()=>new Promise(requestAnimationFrame);
          const until=async test=>{
            for(let i=0;i<180;i++){
              if(test())return;
              await frame();
            }
            throw Error(`timeout ${test}`);
          };
          const canvases=()=>[...document.querySelectorAll('canvas')];
          const button=name=>[...document.querySelectorAll('button')].find(b=>b.textContent===name);
          const ready=()=>document.querySelectorAll('section [data-handle=tx]').length===3;
          const pending=[];
          const override=value=>Object.defineProperty(navigator,'gpu',{configurable:true,value});
          for(let i=0;i<steps;i++){
            if(mode==='tools'){
              for(const open of [true,false]){
                button('View tools').click();
                await until(()=>!!button('Move +1 mm X')===open);
                await frame();
              }
            }else if(mode==='restore'){
              const views=document.querySelector('.views');
              views.style.display='none';
              await until(()=>canvases().every(c=>c.width===1&&c.height===1));
              views.style.display='';
              await until(()=>canvases().every(c=>c.width>1&&c.height>1)&&ready());
            }else if(mode==='mount'||mode==='cancel'){
              const old=canvases();
              if(mode==='cancel')override({requestAdapter:()=>new Promise(resolve=>pending.push(resolve))});
              button('Remount').click();
              await until(()=>old.every(c=>!c.isConnected));
              if(mode==='cancel'){
                await until(()=>pending.length===3);
                override(undefined);
                const unmounted=canvases();
                button('Remount').click();
                await until(()=>unmounted.every(c=>!c.isConnected));
                pending.splice(0).forEach(resolve=>resolve(null));
              }
              await until(ready);
              if(!old.every(c=>c.getContext('webgl2').isContextLost()))throw Error('retained surface');
            }
            await frame();
          }
          await frame();await frame();
          if(!ready()||button('Move +1 mm X')||document.querySelector('[role=alert]'))throw Error('invalid end state');
          return {navigation:performance.getEntriesByType('navigation')[0].type,
            adapter:document.querySelector('section small').title,elements:document.querySelectorAll('*').length};
        },{mode,steps:n-previous});
        previous=n;
        const before=await get();
        await cdp.send('HeapProfiler.collectGarbage');
        const collected=await get();
        const classes=await census(cdp);
        assert.deepEqual(errors,[]);
        assert.equal(navigations,mode==='reload'?2:1);
        appendFileSync(out,JSON.stringify({mode,n,browser:browser.version(),navigations,clears,
          state,first,before,collected,classes})+'\n');
      }
      console.log(mode,'finished');
    }finally{await browser.close();}
  }
}finally{server.close();}
