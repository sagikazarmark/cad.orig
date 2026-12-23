// Class-only paths to Chromium's native WebGL contexts. Never persist the
// snapshot, node IDs, strings, property names, URLs or document contents.
import {serve} from './browser05.mjs';
import {chromium} from 'playwright';
import {appendFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';

function paths({snapshot:{meta,node_count:count},nodes,edges,strings},first,last){
  const field=(fields,key)=>{
    const i=fields.indexOf(key);
    assert(i>=0,key);
    return i;
  };
  const nf=meta.node_fields,ef=meta.edge_fields;
  const type=field(nf,'type'),name=field(nf,'name'),id=field(nf,'id');
  const degree=field(nf,'edge_count'),state=field(nf,'detachedness');
  const dest=field(ef,'to_node'),kind=field(ef,'type');
  const nt=i=>meta.node_types[type][nodes[i*nf.length+type]];
  const label=i=>strings[nodes[i*nf.length+name]];
  const category=i=>{
    const t=nt(i),s=label(i);
    if(t==='native'&&s.startsWith('<canvas'))return 'native:canvas';
    if(t==='native'&&s.startsWith('<'))return 'native:element';
    if(['object','native'].includes(t)&&/^[A-Za-z][A-Za-z0-9_:]{0,62}$/.test(s))return `${t}:${s}`;
    return t;
  };
  const offset=new Uint32Array(count+1),contexts=[];
  assert.equal(nodes.length,count*nf.length);
  for(let i=0;i<count;i++){
    offset[i+1]=offset[i]+ef.length*nodes[i*nf.length+degree];
    if(nt(i)==='native'&&label(i)==='WebGL2RenderingContext')contexts.push(i);
  }
  assert.equal(offset[count],edges.length);
  assert(contexts.length>=3);
  // One shortest graph path per context. Weak edges and V8 shortcuts
  // are excluded. This does not establish a unique retaining owner.
  const queue=new Uint32Array(count),parent=new Int32Array(count).fill(-1);
  parent[0]=0;
  let end=1;
  for(let start=0;start<end;start++){
    const i=queue[start];
    for(let j=offset[i];j<offset[i+1];j+=ef.length){
      const t=meta.edge_types[kind][edges[j+kind]];
      if(t==='weak'||t==='shortcut')continue;
      const to=edges[j+dest]/nf.length;
      if(parent[to]!==-1)continue;
      parent[to]=i;
      queue[end++]=to;
    }
  }
  const current=new Set(),records=[];
  for(const index of contexts){
    const key=nodes[index*nf.length+id];
    current.add(key);
    const chain=[];
    if(parent[index]!==-1){
      for(let i=index;i!==0;i=parent[i])chain.push(category(i));
    }
    records.push({initial:first?.has(key)??true,previous:last?.has(key)??false,
      detached:nodes[index*nf.length+state]===2,chain:chain.reverse()});
  }
  return {current,records};
}

async function observe(cdp,first,last){
  await cdp.send('HeapProfiler.collectGarbage');
  const chunks=[];
  const receive=({chunk})=>chunks.push(chunk);
  cdp.on('HeapProfiler.addHeapSnapshotChunk',receive);
  try{
    await cdp.send('HeapProfiler.takeHeapSnapshot',{exposeInternals:true,reportProgress:false});
    return paths(JSON.parse(chunks.join('')),first,last);
  }finally{cdp.off('HeapProfiler.addHeapSnapshotChunk',receive);}
}

async function drive({mode,steps,drain}){
  const frame=()=>new Promise(requestAnimationFrame);
  const list=()=>Array.from(document.querySelectorAll('canvas'));
  const context=c=>c.getContext('webgl2');
  const ready=()=>mode==='plain'||document.querySelectorAll('section [data-handle=tx]').length===3;
  const until=async check=>{
    for(let j=0;j<180;j++){
      if(check())return;
      await frame();
    }
    throw Error('unsettled context control');
  };
  const remount=()=>[...document.querySelectorAll('button')].find(b=>b.textContent==='Remount').click();
  for(let j=0;j<steps;j++){
    if(drain||mode==='idle'){await frame();continue;}
    const old=list();
    if(mode==='plain'){
      for(const canvas of old){
        context(canvas).getExtension('WEBGL_lose_context').loseContext();
        const fresh=document.createElement('canvas');
        canvas.replaceWith(fresh);
        context(fresh).clear(WebGL2RenderingContext.COLOR_BUFFER_BIT);
      }
    }else if(mode==='cancel'){
      const pending=[];
      Object.defineProperty(navigator,'gpu',{configurable:true,value:{
        requestAdapter:()=>new Promise(resolve=>pending.push(resolve))}});
      remount();
      await until(()=>pending.length===3&&old.every(c=>!c.isConnected));
      Object.defineProperty(navigator,'gpu',{configurable:true,value:undefined});
      const abandoned=list();
      remount();
      await until(()=>abandoned.every(c=>!c.isConnected));
      pending.splice(0).forEach(resolve=>resolve(null));
    }else remount();
    await until(()=>old.every(c=>!c.isConnected&&context(c).isContextLost())&&ready());
    await frame();
  }
  await frame();await frame();
  const active=list();
  if(active.length!==3||!ready()||active.some(c=>context(c).isContextLost())||
     document.querySelector('[role=alert]'))throw Error('invalid active views');
  const gl=context(active[0]),ext=gl.getExtension('WEBGL_debug_renderer_info');
  return gl.getParameter(ext?.UNMASKED_RENDERER_WEBGL??gl.RENDERER);
}

const [site,out]=process.argv.slice(2);
writeFileSync(out,'',{flag:'wx',mode:0o600});
const server=await serve(site);
try{
  for(const mode of ['idle','plain','mount','cancel']){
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
      if(mode==='plain')await page.setContent('<canvas></canvas><canvas></canvas><canvas></canvas>');
      else{
        await page.addInitScript(()=>Object.defineProperty(navigator,'gpu',{configurable:true,value:undefined}));
        await page.goto(server.root);
        await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
      }
      const cdp=await page.context().newCDPSession(page);
      await cdp.send('HeapProfiler.enable');
      let first,last,prev=0;
      for(const n of [0,1,2,20,40,'drain']){
        const adapter=await page.evaluate(drive,{mode,steps:n==='drain'?60:n-prev,drain:n==='drain'});
        const {current,records}=await observe(cdp,first,last);
        first??=current;
        last=current;
        prev=n;
        appendFileSync(out,JSON.stringify({mode,n,browser:browser.version(),adapter,errors,records})+'\n');
        assert.deepEqual(errors,[]);
        assert.equal(first.size,3);
        console.log(mode,n,records.length,records.filter(r=>r.initial).length,
          records.filter(r=>r.previous).length,records.filter(r=>r.detached).length);
      }
    }finally{await browser.close();}
  }
}finally{server.close();}
