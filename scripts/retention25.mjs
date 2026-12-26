// Matched multi-viewport edits; compare with the cold renderer on the same adapter.
import {args,diagnostics,frames,serve,session} from './browser05.mjs';
import {createHash} from 'node:crypto';
import {PNG} from 'pngjs';
import assert from 'node:assert/strict';

const [before,after] = process.argv.slice(2);
assert(before && after,'Usage: node scripts/retention25.mjs M2_DIST NEW_DIST');
const hash = data => createHash('sha256').update(data).digest('hex');
const report = {};
const modes = ['m2','retained','uncached'];
const count = process.env.SMOKE==='1' ? 2 : 20;

async function* exercise(mode) {
  const server = await serve(mode==='m2' ? before : after);
  const {page:p,browser,errors} = await session({noGpu:process.env.NO_GPU==='1'});
  const log = report[mode] = {browser:browser.version(),args,headed:process.env.HEADED==='1',errors,placements:[],order:[]};
  const field = name=>p.locator(`input[name="${name}"]`);
  const row = id=>p.click(`[data-instance="${id}"]`);
  const button = name=>p.getByRole('button',{name,exact:true}).click();
  const state = ()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
  const ready = async (after=0) => {
    await p.waitForFunction(prev=>{
      const e = JSON.parse(document.querySelector('main')?.dataset.engine || 'null');
      const panels = [...document.querySelectorAll('section')];
      return e?.can_export && e.accepted>prev && e.accepted===e.revision &&
        panels.length===3 && panels.every(el=>JSON.parse(el.dataset.frame||'null')?.revision===e.accepted);
    },after);
    return state();
  };
  const capture = async () => {
    // Submission can precede composition. The three headed windows overlap.
    await p.bringToFront();
    await p.evaluate(async ()=>{
      await window.testGPU?.queue.onSubmittedWorkDone();
      for (let i=0;i<4;i++) await new Promise(resolve=>requestAnimationFrame(resolve));
    });
    const images = [];
    for (let i=0;i<3;i++) {
      const {data,width,height} = PNG.sync.read(await p.locator('canvas').nth(i).screenshot({
        path:process.env.SHOTS ? `${process.env.SHOTS}/${mode}-${log.shot||0}-${i}.png` : undefined
      }));
      // Fractional CSS canvas rectangles can include the surrounding divider
      // and the adjacent panel's focus ring. Compare all interior RGBA bytes.
      const interior = new PNG({width:width-4,height:height-4});
      PNG.bitblt({data,width,height},interior,2,2,width-4,height-4,0,0);
      assert(new Set(data).size>10);
      let colored=0;
      for(let j=0;j<data.length;j+=4) if (Math.abs(data[j]-data[j+2])>40) colored++;
      assert(colored>500,`empty view ${i} (${mode})`);
      images.push({width,height,sha256:hash(interior.data)});
    }
    log.shot = (log.shot||0)+1;
    return images;
  };
  const edit = async action => {
    const rev = (await state()).accepted;
    await action();
    const e = await ready(rev);
    return {revision:e.accepted,cache:e.manifest.cache,frames:await frames(p)};
  };
  try {
    await p.addInitScript(()=>{
      document.addEventListener('click',ev=>{
        if (ev.target.closest('button[type=submit]')) window.applied=performance.now();
      },true);
    });
    // The frozen M2 control predates the split.
    const app = mode==='m2' ? 'studio' : 'customizer';
    await p.goto(`${server.root}/${app}/?model=assembly&multi&debug`+(mode==='uncached'?'&uncached':''));
    // Exclude non-GPU overlays: text antialiasing can vary across captures.
    await p.addStyleTag({content:'section .caption,section svg { visibility:hidden !important }'});
    const first = await ready();
    log.device = await diagnostics(p);
    log.initial = await frames(p);
    log.startBytes = first.bytes;
    assert.equal(first.manifest.cache.solid_builds,3);
    yield;
    for (let i=1;i<=count;i++) {
      if (process.env.HEADED==='1') await p.bringToFront();
      // Unlike the historical fixed +17° series, change both every time.
      const angle = 17*i/count, x = 2*i/count;
      await field('x').fill(String(x));
      await field('rotation').fill(String(angle));
      const prev = await frames(p);
      const sample = await edit(()=>button('Apply'));
      const start = await p.evaluate(()=>window.applied);
      const e = await state();
      const {pose} = e.manifest.instances[0];
      assert.deepEqual(pose.translation,[x,0,0]);
      assert.deepEqual(pose.rotation,[0,0,angle]);
      assert.equal(sample.cache.solid_builds,0);
      assert.equal(sample.cache.mesh_hits,3);
      const ms = Math.max(...sample.frames.map(f=>f.submitted-start));
      assert(ms>=0);
      const delta = sample.frames.map((f,j)=>f.totalBytes-prev[j].totalBytes);
      assert(delta.every(b=>b>0));
      for (const [j,f] of sample.frames.entries()) {
        if (mode==='m2') {
          assert.equal(delta[j],48816);
          continue;
        }
        assert.equal(f.uncached,mode==='uncached');
        const old = prev[j].total;
        const cold = mode==='uncached';
        assert.equal(f.total.hits-old.hits,cold?0:3);
        assert.equal(f.total.misses-old.misses,cold?3:0);
        assert.equal(f.total.geometry.bytes-old.geometry.bytes,cold?48672:0);
        assert.equal(f.total.geometry.uploads-old.geometry.uploads,cold?15:0);
        assert.equal(f.total.geometry.allocations-old.geometry.allocations,cold?15:0);
        assert.equal(f.total.instances.bytes-old.instances.bytes,4*72);
        assert.equal(f.total.instances.allocations-old.instances.allocations,0);
        assert(f.total.uniforms.bytes>old.uniforms.bytes);
      }
      assert(sample.frames.every(f=>!f.hit && f.triangles===log.initial[0].triangles));
      log.placements.push({...sample,ms,delta,x,angle,bounds:e.manifest.bounds,worker:e.timings,packetBytes:e.bytes,
        decode:e.decode,transfer:e.transfer,encoding:e.encoding});
      yield;
    }
    log.rotated = await capture();
    const [download] = await Promise.all([p.waitForEvent('download'),p.click('#bundle')]);
    assert.equal(await download.failure(),null);
    // ZIP metadata and manifest counters vary. Hash the manufactured geometry.
    const {execFileSync} = await import('node:child_process');
    log.exports = JSON.parse(execFileSync('python3',['-c',`
from hashlib import sha256
from zipfile import ZipFile
import json, sys
with ZipFile(sys.argv[1]) as z:
    print(json.dumps({k:sha256(z.read(k)).hexdigest() for k in z.namelist()
                      if k.endswith(('.stl','.3mf','.glb'))}))
`,await download.path()]));
    assert(Object.keys(log.exports).length>3);
    await download.delete();
    const box = await p.locator('canvas').nth(1).boundingBox();
    await p.mouse.click(box.x+box.width/2,box.y+box.height/2);
    await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(el=>
      JSON.parse(el.dataset.frame).hit?.instance===0));
    log.picked = await frames(p);
    assert(log.picked.every(f=>f.uploaded===0));
    log.highlight = await capture();
    assert.notDeepEqual(log.rotated,log.highlight);
    await row('spacer-left');
    log.changed = await edit(()=>field('/thickness').fill('3.15'));
    assert.equal(log.changed.cache.solid_builds,1);
    assert(log.changed.frames.every(f=>!f.hit));
    log.changedPixels = await capture();
    log.undo = await edit(()=>button('Undo'));
    assert.deepEqual(await capture(),log.rotated);
    log.redo = await edit(()=>button('Redo'));
    assert.deepEqual(await capture(),log.changedPixels);
    log.split = await edit(()=>button('Make independent'));
    assert.equal(log.split.cache.solid_builds,0);
    log.independent = await edit(()=>field('/thickness').fill('6'));
    assert.equal(log.independent.cache.solid_builds,1);
    log.splitPixels = await capture();
    log.restart = await edit(()=>p.click('#restart'));
    assert.deepEqual(await capture(),log.splitPixels);
    if (mode==='retained') {
      for (let j=0;j<3;j++) {
        let last = log.picked[j].total;
        for (const [name,misses] of Object.entries({changed:1,undo:0,redo:0,split:0,independent:1,restart:0})) {
          const next = log[name].frames[j].total;
          assert.equal(next.misses-last.misses,misses,`${name} view ${j}`);
          assert.equal(next.geometry.uploads-last.geometry.uploads,5*misses);
          last = next;
        }
      }
      // Start a click on the plate and replace the scene before release.
      // Submit via the DOM to keep the real pointer captured by the canvas.
      await row('base');
      await field('x').fill('1.9');
      const canvas = p.locator('canvas').nth(1);
      const area = await canvas.boundingBox();
      await p.mouse.move(area.x+area.width/2,area.y+area.height/2);
      await p.mouse.down();
      await edit(()=>p.getByRole('button',{name:'Apply',exact:true}).evaluate(el=>el.click()));
      await p.mouse.up();
      await p.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
      log.stale = await frames(p);
      assert(log.stale.every(f=>!f.hit));
      await p.mouse.click(area.x+area.width/2,area.y+area.height/2);
      await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(el=>
        JSON.parse(el.dataset.frame).hit?.instance===0));
      const current = (await state()).accepted;
      const firstCanvas = await p.locator('canvas').first().elementHandle();
      const gpu = log.device.backend.startsWith('WebGPU');
      await firstCanvas.evaluate(async (canvas,gpu)=>{
        if (gpu) {
          const device = canvas.getContext('webgpu').getConfiguration().device;
          device.destroy();
          await device.lost;
        } else {
          canvas.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext();
        }
      },gpu);
      if (gpu) await p.click('#edges');
      log.loss = await p.locator('[role=alert]').first().innerText();
      assert.match(log.loss,gpu ? /WebGPU device lost/ : /WebGL.*context lost/);
      assert(await p.isEnabled('#export'));
      await p.click('#reset-view');
      await p.waitForFunction(old=>!old.isConnected,firstCanvas);
      assert.equal((await ready()).accepted,current);
      log.remounted = await frames(p);
      assert(log.remounted.every(f=>f.total.geometry.bytes===f.residentBytes &&
        f.total.misses===4 && f.inactiveBytes===0));
      assert.equal(await p.locator('[role=alert]').count(),0);
    }
    assert.deepEqual(errors,[]);
  } finally {
    await browser.close();
    server.close();
  }
}

const runs = modes.map(exercise);
try {
  for (let i=0;i<count+2;i++) {
    // Alternate direction and rotate the starting mode for each pair of
    // edits. Reversal alone would always test retention in the middle.
    const offset = Math.floor(Math.max(0,i-1)/2)%3;
    const indices = [offset, (offset+1)%3, (offset+2)%3];
    if (i%2) indices.reverse();
    for (const [position,index] of indices.entries()) {
      if (i>0 && i<=count) report[modes[index]].order.push(position);
      assert.equal((await runs[index].next()).done,i===count+1);
    }
  }
} finally {
  await Promise.all(runs.map(r=>r.return()));
}
const {m2,retained,uncached} = report;
for (const other of [m2,uncached]) {
  assert.deepEqual(other.device,retained.device);
  assert.deepEqual(other.exports,retained.exports);
  assert.deepEqual(other.picked.map(f=>f.hit),retained.picked.map(f=>f.hit));
}
for (const key of ['rotated','highlight','changedPixels','splitPixels']) {
  assert.deepEqual(retained[key],uncached[key],key);
  assert.deepEqual(retained[key],m2[key],`M2 ${key}`);
}
for (const [i,row] of retained.placements.entries()) {
  const baseline = m2.placements[i].bounds.flat();
  assert(row.bounds.flat().every((v,k)=>Math.abs(v-baseline[k])<1e-5));
  for (const [j,f] of row.frames.entries()) {
    const cold = uncached.placements[i].frames[j];
    assert.deepEqual(f.bounds,cold.bounds);
    // UI JSON uses shortest f32 spellings while the manifest promotes to f64.
    assert.deepEqual(f.bounds.flat().map(Math.fround),row.bounds.flat().map(Math.fround));
    assert.equal(f.bounds.length,2);
    assert(row.delta[j] < uncached.placements[i].delta[j]);
  }
}
console.log(JSON.stringify(report));
