import {observe,hit,pathFor} from './gestures3.mjs';
import {serve,session,diagnostics} from './browser05.mjs';
import {execFileSync,spawnSync} from 'node:child_process';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const out=process.env.RESULTS||'out/m35', cad=`${process.env.CARGO_TARGET_DIR||'target'}/release/cad`;
const server=await serve(process.argv[2]);
const rows=[];
fs.mkdirSync(out,{recursive:true});
function assembly(n,deep) {
  const design=JSON.parse(fs.readFileSync('examples/attached.json'));
  const {instances,definitions}=design.parameters;
  definitions.pop();instances.pop();
  for(let i=3;i<n;i++) {
    const item=structuredClone(instances[1]);
    item.id=`ring-${i}`;item.name=`Ring ${i}`;
    if(deep) Object.assign(item.attachment,{parent:instances[i-1].id,parent_anchor:'top_center'});
    else item.translation=[((i-3)%6)*13,13*(1+Math.floor((i-3)/6)),0];
    instances.push(item);
  }
  return design;
}
function boundary() {
  for(const [n,defs] of [[32,16],[33,16],[32,17]]) {
    const design=assembly(n,true), {definitions,instances}=design.parameters;
    for(let i=2;i<defs;i++){
      const def=structuredClone(definitions[1]);def.id=`d${i}`;
      definitions.push(def);instances[i].definition=def.id;
    }
    const path=`${out}/boundary.json`;
    fs.writeFileSync(path,JSON.stringify(design));
    const r=spawnSync(cad,['validate',path,'--json'],{encoding:'utf8'});
    assert.equal(r.status===0,n===32&&defs===16,r.stderr);
    if(r.status) assert(r.stderr.includes(n===33?'/instances':'/definitions'),r.stderr);
  }
}
async function exercise(n,deep) {
  const {page:p,browser,errors}=await session({noGpu:process.env.NO_GPU==='1',replaceDesign:true});
  const name=`${deep?'chain':'wide'}-${n}`;
  const design=assembly(n,deep);
  let revision=0;
  async function ready(){
    await p.waitForFunction(prev=>{
      const e=probe.engine();
      return e?.failure || (e?.can_export && e.accepted>prev && probe.frames()[0]?.revision===e.accepted);
    },revision);
    const result=await p.evaluate(()=>({e:probe.engine(),f:probe.frames()[0],messages:probe.traffic.splice(0),
      violations:probe.violations.splice(0)}));
    assert(!result.e.failure,result.e.status);
    assert.deepEqual(result.violations,[]);
    if(revision) assert.deepEqual(result.messages.map(m=>[m.kind,m.held]),[['build',false]]);
    revision=result.e.accepted;
    return result;
  }
  try {
    await p.addInitScript(observe);
    await p.goto(server.root+'/customizer/?model=assembly&debug');await ready();
    await p.setInputFiles('#import',{name:'scale.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(design))});
    const start=await ready(), initial=start.e.manifest;
    assert.deepEqual(initial.configuration,design);
    const row={name,n,device:await diagnostics(p),ms:[],moveMs:[],resident:start.f.residentBytes,entries:start.f.entries,
      triangles:start.f.triangles,worker:start.e.capacity,uploads:start.f.total.geometry};
    await p.click(`[data-instance="${design.parameters.instances.at(-1).id}"]`);
    await p.waitForFunction(i=>probe.frames()[0].hit?.instance===i,n-1);
    const b=await p.locator('canvas').boundingBox();
    // Click a point on the top surface halfway between the plate holes.
    const [lo,hi]=start.f.bounds;
    const size=1.07*Math.hypot(...hi.map((x,i)=>x-lo[i]));
    const [x,y,z]=lo.map((v,i)=>[0,0,4][i]-(v+hi[i])/2);
    await p.mouse.click(b.x+b.width/2+(x+y)*b.height/size/Math.SQRT2,
      b.y+b.height/2+(x-y-2*z)*b.height/size/Math.sqrt(6));
    await p.waitForFunction(()=>probe.frames()[0].hit?.instance===0);
    await p.click('#handles');await p.click('#snap');
    let current=start;
    for(let i=0;i<20;i++) {
      const box=await p.evaluate(hit,'tx');
      const [[x,y]]=pathFor(box,current.f.bounds,current.e.manifest.instances[0].pose,0,false,false,i%2?-5:5,1);
      await p.mouse.move(box.x,box.y);await p.mouse.down();await p.mouse.move(x,y);
      const move=await p.evaluate(async()=>{
        await probe.settle();
        const {trace,traffic}=probe;
        if(traffic.length||!probe.trial()) throw Error('unexpected dispatch during drag');
        return trace.views[0].at(-1).submitted-trace.inputs[0].at;
      });
      assert(move>=0);
      row.moveMs.push(move);
      await p.mouse.up();
      current=await ready();
      const at=await p.evaluate(()=>{const t=probe.trace.pointerup;probe.trace=null;return t;});
      row.ms.push(current.f.submitted-at);
      assert.deepEqual(current.f.total.geometry,row.uploads);
      assert.equal(current.e.manifest.cache.solid_builds,0);
      for(const [j,item] of current.e.manifest.instances.entries()){
        const want=[...initial.instances[j].pose.translation];if(i%2===0) want[0]+=5;
        assert.deepEqual(item.pose.translation,want);
      }
    }
    assert.deepEqual(current.e.manifest.configuration,design);
    await p.getByRole('button',{name:'Undo',exact:true}).click();
    current=await ready();assert.equal(current.e.manifest.instances.at(-1).pose.translation[0],initial.instances.at(-1).pose.translation[0]+5);
    const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#save')]);
    await dl.saveAs(`${out}/${name}.json`);
    await p.getByRole('button',{name:'Redo',exact:true}).click();await ready();
    await p.setInputFiles('#import',`${out}/${name}.json`);
    const restored=await ready();
    assert.deepEqual(restored.e.manifest.instances,current.e.manifest.instances);
    const [zip]=await Promise.all([p.waitForEvent('download'),p.click('#bundle')]);
    await zip.saveAs(`${out}/${name}.zip`);
    const worker=JSON.parse(execFileSync('python3',['-c',
      'from zipfile import ZipFile;import sys;print(ZipFile(sys.argv[1]).read("manifest.json").decode())',`${out}/${name}.zip`]));
    assert.deepEqual(worker.instances,current.e.manifest.instances);
    assert.equal(worker.export.build.length,n);
    row.instanceWrites=current.f.total.instances.bytes-start.f.total.instances.bytes;
    const cli=JSON.parse(execFileSync(cad,['generate',`${out}/${name}.json`,'--out',`${out}/${name}`,'--format','step','--json']));
    assert.deepEqual(cli.instances,current.e.manifest.instances);
    assert.equal(JSON.parse(execFileSync(cad,['inspect',`${out}/${name}/assembly.step`,'--json'])).solids,n);
    row.ui=await p.evaluate(()=>testMemory.buffer.byteLength);
    assert.deepEqual(errors,[]);
    rows.push(row);
    fs.writeFileSync(`${out}/scale.json`,JSON.stringify(rows)+'\n');
    console.log(name,'passed');
  } finally {await browser.close();}
}
try {
  boundary();
  for(const n of [3,16,32]) for(const deep of n===3?[true]:[true,false]) await exercise(n,deep);
} finally {server.close();}
