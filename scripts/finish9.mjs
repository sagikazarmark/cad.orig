// DIST=/path/to/site node scripts/finish9.mjs DIR (after finish9.py).
// Use the original CLI inputs in both protocols. Only retained jobs export.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';

const root = process.argv[2];
assert(process.argv.length===3 && root && process.env.DIST, 'Supply DIST and the finish9.py directory');
const text = key => readFileSync(join(root,`${key}.json`),'utf8');
const {accepted,rejected} = JSON.parse(text('cases'));
const inputs = Object.fromEntries([...Object.keys(accepted),...Object.keys(rejected)].map(k=>[k,text(k)]));
const apps = ['customizer','cad-studio'];
const artifact = (app,key,ext) => join(root,`${app}-${key}.${ext}`);
for (const key of ['fillet-80','fillet-100','both-80','both-100','resized','chamfer-80','plain-both'])
  assert(accepted[key].repeat,key);
for (const key of ['excessive-radius','excessive-setback','removed-target','replaced-side','inactive-changed'])
  assert(rejected[key],key);

async function exercise({app,kind,epoch,inputs,accepted,rejected}) {
  const worker = new Worker(`/${app}/engine-worker.js`,{type:'module'});
  const check = (ok,why) => { if (!ok) throw Error(`${app} ${kind}: ${why}`); };
  let revision=0, request=0, denied=0;
  const send = (op,fields={},rev=revision,generation=epoch) => new Promise((resolve,reject)=>{
    const ticket = {protocol:1,kind:op,epoch:generation,revision:rev,request:++request};
    const timer = setTimeout(()=>reject(Error(`${app} ${kind}: timeout ${op} r${rev}`)),20000);
    worker.onerror = e => { clearTimeout(timer); reject(Error(e.message)); };
    worker.onmessage = ({data}) => {
      clearTimeout(timer);
      try {
        check(!data.trap,data.trap);
        for (const k of ['epoch','revision','request']) check(data[k]===ticket[k],`stale ${k}`);
        const meta = JSON.parse(data.meta);
        check(meta.protocol===ticket.protocol,'protocol');
        resolve({...meta,bytes:data.bytes});
      } catch (e) { reject(e); }
    };
    worker.postMessage({...ticket,...fields});
  });
  const deny = async (rev,ext,generation=epoch) => {
    const r = await send('export',{ext,part:'root'},rev,generation);
    check(r.kind==='error' && !r.bytes && !r.manifest,`unexpected ${ext} r${rev}`);
    denied++;
  };
  const builds={}, failures={}, repeats={};
  async function preview(key,repeat=false) {
    const prior = revision++;
    const r = await send(kind,{design:inputs[key],fine:false});
    check(r.kind==='preview' && r.bytes?.length,`${key}: ${JSON.stringify(r.diagnostics || r.message)}`);
    const m = JSON.parse(r.manifest);
    check(m.revision===revision && m.parts.length===1 && m.instances.length===1,key);
    check(m.units==='mm' && !m.diagnostics.length && r.capacity>0,`${key}: preview status`);
    const [part] = m.parts;
    check(part.id==='root' && part.reference===false && part.triangles>0 && part.triangles===m.triangles,
          `${key}: mesh`);
    const c = accepted[key];
    const attested = ['plate','pocket','round'].includes(m.configuration.parameters.root.id);
    check(Object.hasOwn(m,'selection_source')===attested && m.selection_source===c.selection_source,
          `${key}: selection source`);
    const row = {revision,status:r.kind,bytes:r.bytes.length,triangles:m.triangles,capacity:r.capacity,
      design:m.configuration,volume:part.volume_mm3,bounds:part.bounds,source:m.selection_source};
    await deny(prior,'step');
    await deny(revision,'step',epoch+1);
    for (const ext of ['step','3mf']) {
      if (kind==='display-v1') {
        await deny(revision,ext);
        continue;
      }
      const a = await send('export',{ext,part:'root'});
      check(a.kind==='artifact' && a.ext===ext && a.part==='root' && a.bytes?.length,
            `${key}: missing ${ext}: ${a.message}`);
      await window.saveExport(app,key,ext,[...a.bytes],repeat);
    }
    return row;
  }
  try {
    const start = await send('start');
    check(start.kind==='ready' && start.coupon>0,'startup');
    for (const key of Object.keys(accepted)) builds[key] = await preview(key);
    const lastGood = revision;
    for (const key of Object.keys(rejected)) {
      ++revision;
      const r = await send(kind,{design:inputs[key],fine:false});
      check(r.kind==='modeling' && !r.bytes && !r.manifest,`${key}: expected modeling refusal`);
      failures[key] = r.diagnostics;
      for (const ext of ['step','3mf']) {
        await deny(lastGood,ext);
        await deny(revision,ext);
      }
    }
    // Rebuild after refusals in the same worker, with fresh tickets.
    for (const [key,c] of Object.entries(accepted)) if (c.repeat) repeats[key] = await preview(key,true);
    return {builds,failures,repeats,revision,request,denied};
  } finally { worker.terminate(); }
}

const server = await serve(process.env.DIST);
const {page,browser,errors} = await session({noGpu:true});
try {
  await page.route(server.root+'/',r=>r.fulfill({contentType:'text/html',
    body:'<!doctype html><link rel="icon" href="data:,">'}));
  await page.goto(server.root+'/');
  await page.exposeFunction('saveExport',(app,key,ext,bytes,repeat)=>{
    assert(apps.includes(app) && Object.hasOwn(accepted,key) && ['step','3mf'].includes(ext));
    const name = repeat ? key+'-repeat' : key;
    const data = Buffer.from(bytes);
    if (ext==='step') {
      assert(accepted[key].steps.includes(`${app}-${name}.step`));
      assert(data.toString('ascii',0,32).includes('ISO-10303-21;'),name);
      assert(data.subarray(-64).toString('ascii').includes('END-ISO-10303-21;'),name);
    } else {
      assert.equal(data.readUInt32LE(0),0x04034b50);
      if (repeat) assert(data.equals(readFileSync(artifact(app,key,ext))),`${app} ${key}: changed 3MF`);
    }
    writeFileSync(artifact(app,name,ext),data,{flag:'wx'});
  });
  const report = {};
  let epoch = 0;
  for (const app of apps) for (const kind of ['build','display-v1']) {
    const result = await page.evaluate(exercise,{app,kind,epoch:++epoch,inputs,accepted,rejected});
    assert.deepEqual(result.failures,Object.fromEntries(Object.entries(rejected).map(([k,d])=>[k,[d]])));
    for (const [key,c] of Object.entries(accepted)) {
      const first = result.builds[key];
      for (const row of c.repeat ? [first,result.repeats[key]] : [first]) {
        assert.deepEqual(row.design,JSON.parse(inputs[key]),key);
        assert(Math.abs(row.volume-c.volume)<=.001,`${key}: ${row.volume} mm³`);
        assert.equal(row.bounds.length,2);
        for (const [i,point] of row.bounds.entries()) {
          assert.equal(point.length,3);
          assert(point.every((x,j)=>Math.abs(x-c.bounds[i][j])<=.0001),key);
        }
        assert.equal(row.triangles,first.triangles,key);
        assert.equal(row.bytes,first.bytes,key);
      }
    }
    report[`${app}-${kind}`] = result;
    console.log(app,kind,Object.keys(result.builds).length,'accepted,',Object.keys(result.failures).length,
      'refused,',Object.keys(result.repeats).length,'repeated,',result.denied,'exports denied');
  }
  assert.deepEqual(errors,[]);
  writeFileSync(join(root,'workers.json'),JSON.stringify(report,null,2),{flag:'wx'});
} finally {
  await browser.close();
  server.close();
}
