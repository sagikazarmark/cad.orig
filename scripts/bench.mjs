// Run after scripts/ui.sh a shell webgpu webgl auto and scripts/worker.sh.
import {serve,session,ready,frames,diagnostics,pixels,args} from './browser05.mjs';
import fs from 'node:fs';
import os from 'node:os';
import {execFileSync} from 'node:child_process';
import {gzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
import {performance} from 'node:perf_hooks';

const builds=(process.env.BUILDS||'a,webgpu,webgl,auto').split(',');
const rounds=Number(process.env.ROUNDS||3);
const duration=Number(process.env.ORBIT_MS||1500);
const edits=Number(process.env.EDITS||10);
const max=Number(process.env.MAX_TRIANGLES||1_000_000);
const output=process.env.RESULTS||'out/bench05';
for (const n of [rounds,duration,edits,max]) assert(Number.isSafeInteger(n)&&n>0);
assert(builds.every(b=>['a','webgpu','webgl','auto'].includes(b)));
fs.mkdirSync(output,{recursive:true});
const payload={};
for(const name of new Set([...builds,'cad','shell'])) {
  const dir=`dist/${name}`;
  if(!fs.existsSync(dir))continue;
  const files=fs.readdirSync(dir,{recursive:true}).filter(f=>/\.(js|wasm|html)$/.test(f));
  payload[name]=Object.fromEntries(files.map(f=>{
    const b=fs.readFileSync(`${dir}/${f}`);
    return [f,[b.length,gzipSync(b,{level:9}).length]];
  }));
}
let commit;
try {commit=execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim();}catch{}
const results={date:new Date().toISOString(),commit,host:[os.platform(),os.release(),os.arch(),os.cpus()[0].model],
  args,rounds,duration,edits,max,payload,runs:[]};
const save=()=>fs.writeFileSync(output+'/results.json',JSON.stringify(results));
const memory=p=>p.evaluate(()=>({ui:(window.testMemory||window.uiWasm?.memory)?.buffer.byteLength,js:performance.memory?.usedJSHeapSize}));
const cadTrace=p=>p.evaluate(()=>JSON.parse(document.querySelector('[data-engine]').dataset.engine));
const now=p=>p.evaluate(()=>performance.now());
async function startup(p,base,legacy) {
  const t=performance.now();
  await p.goto(base+(legacy?'':'?cad'));
  if(legacy)await p.waitForFunction(()=>window.metrics?.live);
  else await ready(p);
  const firstFrame=legacy?await p.evaluate(()=>metrics.live):(await frames(p))[0].submitted;
  const visible=await pixels(p);
  const visibleCheckMs=performance.now()-t;
  return {visibleCheckMs,point:visible.point,adapter:await diagnostics(p),
    engine:legacy?await p.evaluate(()=>metrics):await cadTrace(p),
    submitted:firstFrame,
    memory:await memory(p)};
}
async function interaction(p,legacy,point) {
  return p.evaluate(async({legacy,point,duration})=>{
    const canvas=document.querySelector('canvas'),box=canvas.getBoundingClientRect();
    const read=()=>legacy?{frames:metrics.frames,submitted:metrics.last,submitMs:metrics.submit,hit:document.querySelector('#selection').innerText!=='None'}:JSON.parse(document.querySelector('section').dataset.frame);
    const send=(type,x,y)=>canvas.dispatchEvent(new PointerEvent(type,{bubbles:true,pointerId:1,clientX:box.left+box.width*x,clientY:box.top+box.height*y}));
    const raf=()=>new Promise(requestAnimationFrame);
    const until=async n=>{
      const start=performance.now();
      while(read().frames===n){
        if(performance.now()-start>10000) throw Error('No submitted frame');
        await raf();
      }
      return read();
    };
    const initial=read();
    await new Promise(r=>setTimeout(r,500));
    const idleDraws=read().frames-initial.frames;
    const clicks=[];
    for(let i=0;i<5;i++){
      for(const select of [true,false]){
        const [x,y]=select?point:[.005,.005];
        const n=read().frames,start=performance.now();
        send('pointerdown',x,y);send('pointerup',x,y);
        const f=await until(n);
        if(Boolean(f.hit)!==select)throw Error(`Unexpected hit at ${x},${y}: ${f.hit}`);
        if(!legacy && f.bytes!==0) throw Error('Selection reuploaded geometry');
        clicks.push({select,ms:f.submitted-start,pick:f.pickMs,submit:f.submitMs,hit:f.hit});
      }
    }
    const intervals=[],submissions=[];
    send('pointerdown',.3,.3);
    const start=performance.now();
    let prev=read(),i=0;
    do {
      send('pointermove',.3+(++i)*2/box.width,.3);
      await raf();
      const f=read();
      if(f.frames!==prev.frames){
        if(prev.submitted>=start)intervals.push(f.submitted-prev.submitted);
        submissions.push(f.submitMs);
        prev=f;
      }
    } while(performance.now()-start<duration);
    send('pointerup',.5,.3);
    if(intervals.length===0) throw Error('Orbit produced no frame intervals');
    let queueDrainMs=null;
    if(window.testGPU){
      const t=performance.now();
      await window.testGPU.queue.onSubmittedWorkDone();
      queueDrainMs=performance.now()-t;
    }
    if(!legacy && read().uploads!==initial.uploads)throw Error('Orbit reuploaded geometry');
    return {initial,idleDraws,clicks,intervals,submissions,queueDrainMs};
  },{legacy,point,duration});
}
async function linkedViews(p,url) {
  await p.goto(url+'?multi');await ready(p,3);
  const {point}=await pixels(p);
  const samples=await p.evaluate(async point=>{
    const c=document.querySelector('canvas'),box=c.getBoundingClientRect();
    const read=()=>[...document.querySelectorAll('section')].map(s=>JSON.parse(s.dataset.frame));
    const start=read(), samples=[];
    for(let i=0;i<10;i++){
      const select=i%2===0;
      const [x,y]=select?point:[.005,.005];
      const t=performance.now();
      for(const type of ['pointerdown','pointerup'])c.dispatchEvent(new PointerEvent(type,
        {bubbles:true,pointerId:1,clientX:box.left+box.width*x,clientY:box.top+box.height*y}));
      while(read().some(f=>Boolean(f.hit)!==select)){
        if(performance.now()-t>5000)throw Error('Missing synchronized selection');
        await new Promise(requestAnimationFrame);
      }
      const end=read();
      if(end.some((f,j)=>f.uploads!==start[j].uploads||JSON.stringify(f.hit)!==JSON.stringify(end[0].hit)))
        throw Error('Unexpected shared selection or upload');
      samples.push({select,submitMs:end.map(f=>f.submitted-t)});
    }
    return {start,samples};
  },point);
  return {...samples,memory:await memory(p)};
}
async function detail(p,url,legacy,r) {
  r.edits=[];
  for(let i=0;i<edits+2;i++) {
    const t=await now(p);
    const rev=legacy?await p.evaluate(()=>metrics.accepted):(await frames(p))[0].revision;
    await p.fill(legacy?'#gap':'[name=gap]',i%2===edits%2?'0.60':'0.15');
    await p.waitForFunction(({legacy,rev})=>legacy?metrics.frameRevision>rev:JSON.parse(document.querySelector('section').dataset.frame).revision>rev,{legacy,rev});
    const frame=legacy?await p.evaluate(()=>({submitted:metrics.last,submitMs:metrics.submit,uploadMs:metrics.upload} )):(await frames(p))[0];
    r.edits.push({warmup:i<2,msIncludingInput:frame.submitted-t,frame,memory:await memory(p),engine:legacy?await p.evaluate(()=>metrics):await cadTrace(p)});
  }
  r.scenes=[];
  const measure=async(mode,target,load={})=>{
    const {point}=await pixels(p);
    const sample={mode,target,...load,memory:await memory(p),adapter:await diagnostics(p)};
    r.scenes.push(sample);
    Object.assign(sample,await interaction(p,legacy,point));
    console.log(r.build,mode,target,sample.intervals.length,'intervals');
    save();
  };
  await measure('gauge',1744);
  if(legacy) {
    await p.evaluate(()=>{window.stress(true);window.fit()});
    await p.waitForFunction(()=>metrics.triangles>=100000);
    await p.waitForTimeout(250);
    return measure('gauges',await p.evaluate(()=>metrics.triangles));
  }
  await p.goto(url+'?bench&gauges');await ready(p);
  assert.equal((await frames(p))[0].triangles,111616);
  await measure('gauges',111616);
  r.linked=await linkedViews(p,url);
  for(const mode of ['mesh','objects','instances']) {
    await p.goto(url+'?bench');await ready(p);
    const select=async(name,value)=>{
      const n=(await frames(p))[0].uploads;
      await p.selectOption(`[name=${name}]`,String(value));
      await p.waitForFunction(n=>JSON.parse(document.querySelector('section').dataset.frame).uploads>n,n);
    };
    if(mode!=='mesh')await select('mode',mode);
    for(const size of [2000,100000,500000,1000000,5000000].filter(n=>n<=max)) {
      if(size!==2000)await select('size',size);
      const n=(await frames(p))[0].uploads;
      const start=await now(p);
      await p.getByText('Replace model',{exact:true}).click();
      await p.waitForFunction(n=>JSON.parse(document.querySelector('section').dataset.frame).uploads>n,n);
      const [replacement]=await frames(p);
      await measure(mode,size,{replaceIncludingInputMs:replacement.submitted-start,replacement});
      await p.getByText('Reset',{exact:true}).click();
    }
  }
}
const server=await serve();
try {
  for(let trial=0;trial<rounds;trial++){
    for(const build of trial%2?[...builds].reverse():builds){
      const {browser,page,errors}=await session();
      const run={build,trial,browser:browser.version(),errors};
      results.runs.push(run);
      const url=`${server.root}/${build}/`;
      try{
        const cdp=await page.context().newCDPSession(page);
        await cdp.send('Network.setCacheDisabled',{cacheDisabled:true});
        run.cold=await startup(page,url,build==='a');
        console.log(build,trial,run.cold.adapter);
        await cdp.send('Network.setCacheDisabled',{cacheDisabled:false});
        await startup(page,url,build==='a'); // populate HTTP cache
        run.warm=await startup(page,url,build==='a');
        if(trial===rounds-1)await detail(page,url,build==='a',run);
        assert.deepEqual(errors,[]);
      }catch(e){
        run.failure=String(e);
        console.warn(build,run.failure,errors);
      }finally{save();await browser.close()}
    }
  }
}finally{server.close()}
console.log(`Saved ${output}/results.json; ${results.runs.filter(r=>r.failure).length} failed runs`);
if(results.runs.some(r=>r.failure))process.exitCode=1;
