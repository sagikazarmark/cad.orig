// Compare build profiles on the same large scene, with M2 worker and renderer.
import {serve,session,diagnostics} from './browser05.mjs';
import {existsSync,symlinkSync} from 'node:fs';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';

const [base,...names] = process.argv.slice(2);
const samples = Number(process.env.SAMPLES || 20);
const rows = {};
async function* app(name) {
  const dir = resolve(base,'out/profiles',name);
  if (!existsSync(`${dir}/cad`)) symlinkSync(resolve(base,'dist/cad'),`${dir}/cad`);
  const server = await serve(dir);
  const {browser,page,errors} = await session({noGpu:process.env.NO_GPU==='1'});
  const run = rows[name] = {browser:browser.version(),errors,edits:[]};
  try {
    await page.goto(server.root+'/customizer/?model=nuc-rackmount&debug');
    let revision = 0;
    async function read() {
      await page.waitForFunction(prev=>{
        const e = JSON.parse(document.querySelector('main')?.dataset.engine || 'null');
        return e?.can_export && e.accepted>prev &&
          JSON.parse(document.querySelector('section')?.dataset.frame || 'null')?.revision===e.accepted;
      },revision);
      const sample = await page.evaluate(()=>{
        const {received,decode,bytes,accepted,manifest} = JSON.parse(document.querySelector('main').dataset.engine);
        const {submitted,uploadMs,triangles} = JSON.parse(document.querySelector('section').dataset.frame);
        return {revision:accepted,decode,bytes,triangles,uploadMs,receiptToSubmit:submitted-received,
          builds:manifest.cache.solid_builds,device:manifest.configuration.parameters.device};
      });
      revision = sample.revision;
      return sample;
    }
    run.initial = await read();
    run.adapter = await diagnostics(page);
    for (let i=0;i<samples+2;i++) {
      const label = i%2 ? 'nuc7' : 'nuc8';
      await page.locator('select[name="/device"]').selectOption({label});
      const row = await read();
      assert.equal(row.device,label);
      if (i>=2) {
        assert.equal(row.builds,0);
        run.edits.push(row);
      }
      yield;
    }
    assert.deepEqual(errors,[]);
  } finally {
    await browser.close();
    server.close();
  }
}
assert(names.length);
const runs = names.map(app);
try {
  for (let i=0;i<samples+3;i++) {
    for (const r of i%2 ? runs.toReversed() : runs) {
      assert.equal((await r.next()).done,i===samples+2);
    }
  }
} finally {
  await Promise.all(runs.map(r=>r.return()));
}
for (const run of Object.values(rows)) {
  assert.deepEqual(run.adapter,rows[names[0]].adapter);
  const inputs = ({edits})=>edits.map(({bytes,triangles,device})=>[bytes,triangles,device]);
  assert.deepEqual(inputs(run),inputs(rows[names[0]]));
}
console.log(JSON.stringify(rows));
