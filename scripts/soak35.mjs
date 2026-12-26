// Use real pointer capture; one snapped move per release to keep long runs practical.
import {observe, hit, pathFor} from './gestures3.mjs';
import {serve,session,diagnostics} from './browser05.mjs';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import fs from 'node:fs';

const root=process.env.RESULTS||'out/m35';
const read=file=>JSON.parse(fs.readFileSync(file));
const steps=Number(process.env.STEPS || (process.env.SMOKE==='1'?12:1000));
assert(steps>0 && steps%4===0);
const server=await serve(process.argv[2]);
const scenarios=process.argv.slice(3);
function fixture(name) {
  const design=read('examples/attached.json');
  const {definitions,instances}=design.parameters;
  if(name==='plain') { definitions.pop();instances.pop(); }
  if(name==='embedded') {
    const ref=read('examples/reference.json').parameters.definitions[0];
    const step=fs.readFileSync(`${root}/drilled.step`,'ascii');
    Object.assign(ref.component.parameters,{step,sha256:createHash('sha256').update(step).digest('hex')});
    definitions.push(ref);
    for (const z of [-8,12]) instances.push({id:`copy${instances.length}`,name:'Bracket',
      definition:ref.id,translation:[0,0,z],rotation:[0,0,0]});
  }
  return design;
}
async function run(name) {
  const design=fixture(name);
  const {page:p,browser,errors}=await session({noGpu:process.env.NO_GPU==='1',replaceDesign:true});
  const cdp=await p.context().newCDPSession(p);
  const tree=process.env.HEAP_CLASSES==='1';
  const log={name,steps,browser:browser.version(),samples:[],started:new Date().toISOString()};
  const save=()=>fs.writeFileSync(`${root}/${name}.json`,JSON.stringify(log)+'\n');
  const button=name=>p.getByRole('button',{name,exact:true});
  let rev=0, baseline, count=0;
  async function ready() {
    await p.waitForFunction(prev=>{
      const e=probe.engine(), f=probe.frames();
      return e?.failure || (e?.can_export && e.accepted>prev && f.length===1 && f[0]?.revision===e.accepted);
    },rev);
    const r=await p.evaluate(()=>{
      const e=probe.engine(), m=e.manifest;
      return {revision:e.accepted,failure:e.failure,status:e.status,instances:m.instances,cache:m.cache,
        frame:probe.frames()[0],messages:probe.traffic.splice(0),errors:probe.violations.splice(0)};
    });
    assert(!r.failure,r.status);
    assert.deepEqual(r.errors,[]);
    assert(!r.messages.some(t=>t.held));
    if(rev) {
      assert.equal(r.revision,rev+1);
      assert.deepEqual(r.messages.map(t=>t.kind),['build']);
    }
    rev=r.revision;
    if(baseline) {
      assert.deepEqual(r.frame.total.geometry,baseline.frame.total.geometry);
      assert.equal(r.cache.solid_builds+r.cache.mesh_misses,0);
    }
    return r;
  }
  async function sample(phase,round) {
    await p.evaluate(()=>probe.settle());
    await cdp.send('HeapProfiler.collectGarbage');
    const mem=await p.evaluate(async ()=>{
      const a=await import('/customizer/customizer.js');
      const e=probe.engine(), f=probe.frames()[0];
      const history=document.querySelector('[data-undo]').dataset;
      const source=e.manifest.configuration.parameters.definitions.reduce((n,d)=>n+(d.component.parameters.step?.length||0),0);
      return {live:a.live_bytes(),count:a.live_count(),ui:testMemory.buffer.byteLength,worker:e.capacity,
        marks:performance.getEntriesByType('mark').length,measures:performance.getEntriesByType('measure').length,
        undo:+history.undo,redo:+history.redo,historyBytes:+history.source,currentSource:source,
        bodies:e.manifest.instances.length,cache:e.manifest.cache,entries:f.entries,resident:f.residentBytes,total:f.total};
    });
    assert(mem.undo+mem.redo<=64);
    if(!process.env.BASELINE) assert.equal(mem.marks+mem.measures,0,'unexpected persistent User Timing entries');
    if(phase==='fresh') assert.equal(mem.undo+mem.redo+mem.historyBytes,0);
    const sample={phase,commits:count,round,...mem,heap:(await cdp.send('Runtime.getHeapUsage')).usedSize,
      dom:await cdp.send('Memory.getDOMCounters')};
    if(tree && ((phase==='cycle' && [200,600,1000,2000,5000].includes(count)) ||
                [1,100,200,300,400,500].includes(round))) {
      // Retain totals by V8 node type only; never save snapshot strings.
      const chunks=[];
      const push=({chunk})=>chunks.push(chunk);
      cdp.on('HeapProfiler.addHeapSnapshotChunk',push);
      await cdp.send('HeapProfiler.takeHeapSnapshot',{reportProgress:false});
      cdp.off('HeapProfiler.addHeapSnapshotChunk',push);
      const {nodes,strings,snapshot:{meta}}=JSON.parse(chunks.join(''));
      const fields=meta.node_fields, types=meta.node_types[fields.indexOf('type')];
      sample.classes={};
      const native=new Map();
      for(let j=0;j<nodes.length;j+=fields.length) {
        const type=types[nodes[j+fields.indexOf('type')]];
        const entry=sample.classes[type]??={count:0,bytes:0};
        entry.count++;
        entry.bytes+=nodes[j+fields.indexOf('self_size')];
        if(type==='native') {
          const key=strings[nodes[j+fields.indexOf('name')]];
          native.set(key,(native.get(key)||0)+1);
        }
      }
      if(process.env.LOCAL_TYPES) console.log(count,[...native].sort((a,b)=>b[1]-a[1]).slice(0,25));
    }
    if(round) log.replacements.push(sample);
    else log.samples.push(sample);
    save();
    console.log(name,phase,count,mem.live,mem.count,mem.historyBytes);
  }
  async function check() {
    assert.deepEqual(await p.evaluate(()=>probe.engine().manifest.configuration),design);
    assert.deepEqual(errors,[]);
  }
  try {
    await p.addInitScript(observe);
    if(process.env.STACKS) await p.addInitScript(()=>{
      window.profile_change=(old,next,size)=>{
        if(!window.blocks) return;
        if(old) blocks.delete(old);
        if(next && !window.frozen && blocks.size<100000) blocks.set(next,[size,new Error()]);
      };
    });
    await p.goto(server.root+'/customizer/?model=assembly&debug');
    await ready();
    await p.setInputFiles('#import',{name:'fixture.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(design))});
    let current=baseline=await ready();
    log.device=await diagnostics(p);
    await check();
    await p.click('#handles');await p.click('#snap');
    await p.locator('#snap[aria-pressed=true]').waitFor();
    await sample('start');
    async function move(handle,d,cancel=false) {
      const {x,y,...rest}=await p.evaluate(hit,handle);
      const [[u,v]]=pathFor({x,y,...rest},current.frame.bounds,current.instances[0].pose,
        handle==='tx'?0:2,false,handle==='rz',d,1);
      await p.mouse.move(x,y);await p.mouse.down();await p.mouse.move(u,v);
      const trial=await p.evaluate(()=>[probe.trial()?.textContent,probe.traffic.length]);
      assert.deepEqual(trial,[`${handle==='tx'?'X':'Z'} ${d.toFixed(2)} ${handle==='tx'?'mm':'°'}`,0]);
      if(cancel) await p.keyboard.press('Escape');
      await p.mouse.up();
      if(cancel) {
        await p.evaluate(()=>probe.settle());
        assert.deepEqual(await p.evaluate(()=>[probe.engine().revision,probe.traffic.length,!!probe.trial()]),[rev,0,false]);
        return;
      }
      current=await ready();
      count++;
      const i=count%4;
      const a=i===1||i===2?15:0, t=i===2||i===3?5:0;
      const near=(v,b)=>assert(Math.abs(v-b)<1e-8,`${v} != ${b}`);
      for(const [j,x] of [0,-24,24].entries()){
        const {translation,rotation}=current.instances[j].pose;
        const rad=a*Math.PI/180;
        [...translation,...rotation].forEach((v,k)=>near(v,[t+x*Math.cos(rad),x*Math.sin(rad),j?4:0,0,0,a][k]));
      }
      assert.deepEqual(current.instances.slice(3),baseline.instances.slice(3));
    }
    async function branch() {
      await p.click('[data-instance="spacer-left"]');
      await button('Detach in place').click();
      const detached=await ready();
      assert.deepEqual(detached.instances,baseline.instances);
      for(const cmd of ['Undo','Redo','Undo']) {
        await button(cmd).click(); current=await ready();
        assert.deepEqual(current.instances,baseline.instances);
      }
      await check();
      await p.click('[data-instance="base"]');
      for(const orientation of ['Top','Isometric']) await p.selectOption('#orientation',orientation);
      await p.locator('[data-handle=tz]').first().waitFor();
      await move('tx',5,true);
    }
    for(let i=0;i<steps;i+=4) {
      if(i%100===0) await branch();
      if(i===4 && process.env.STACKS) await p.evaluate(()=>{Error.stackTraceLimit=20;window.blocks=new Map();});
      if(i===4 && process.env.STACKS==='cancel') {
        await move('tx',5,true);
        await p.evaluate(()=>{window.frozen=true;});
        await move('tx',5,true);
        await move('tx',5,true);
        const trace=await p.evaluate(()=>{
          const live=window.blocks;window.blocks=null;
          return [...live.values()].map(([size,e])=>[size,e.stack]);
        });
        fs.writeFileSync(`${root}/cancel.json`,JSON.stringify(trace));
      }
      for(const [handle,d] of [['rz',15],['tx',5],['rz',-15],['tx',-5]]) {
        await move(handle,d);
        if(i===4 && process.env.STACKS) await p.evaluate(()=>{window.frozen=true;});
      }
      if(i===4 && process.env.STACKS==='1') {
        const trace=await p.evaluate(()=>{
          const live=window.blocks;window.blocks=null;
          return [...live.values()].map(([size,e])=>[size,e.stack]);
        });
        fs.writeFileSync(`${root}/stacks.json`,JSON.stringify(trace));
      }
      assert(await button('Redo').isDisabled());
      await check();
      if([4,60,64,68].includes(count)||count%100===0||count===steps) await sample('cycle');
    }
    for(let i=0;i<Number(process.env.CANCELS||(steps<100?4:100));i++) {
      if(i && i%100===0) await sample(`cancel-${i}`);
      await move('tx',5,true);
    }
    await check();await sample('cancel');
    if(!process.env.BASELINE && steps>=100) {
      const last=log.samples.at(-1), before=log.samples.find(s=>s.phase==='cycle'&&s.commits===steps);
      assert(Math.abs(last.live-before.live)<=65536 && Math.abs(last.count-before.count)<=256,
        'cancellation retained allocations');
      assert.equal(last.historyBytes,last.currentSource);
    }
    baseline=null;
    await p.setInputFiles('#import','examples/chain.json');await ready();await sample('fresh');
    if(process.env.REPLACE) {
      log.replacements=[];
      const rounds=Number(process.env.REPLACEMENTS||100);
      assert(Number.isInteger(rounds) && rounds>=100 && rounds%10===0);
      for(let i=1;i<=rounds;i++) {
        await p.setInputFiles('#import',{name:'fixture.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(design))});
        await ready();await check();
        await p.click('[data-instance="spacer-left"]');
        await p.click('[data-instance="base"]');
        await p.setInputFiles('#import','examples/chain.json');await ready();
        assert.deepEqual(await p.evaluate(()=>probe.engine().manifest.configuration),read('examples/chain.json'));
        if(i===1||i%10===0) await sample('fresh',i);
      }
    }
    log.finished=new Date().toISOString();
    log.pass=true;
  } catch(e) {log.failure=e.stack;throw e;}
  finally {save();await browser.close();}
}
try {
  for(const name of scenarios.length?scenarios:['attached','embedded','plain']) await run(name);
} finally {server.close();}
