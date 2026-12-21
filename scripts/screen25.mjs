// Run after profiles25.py. Same worker for every UI. Alternating order across rounds.
import {serve,session,diagnostics} from './browser05.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {resolve} from 'node:path';

const [base,...names] = process.argv.slice(2);
const dir = resolve(base,'out/profiles');
const samples = Number(process.env.SAMPLES || 3);
const profiles = JSON.parse(fs.readFileSync(`${dir}/report.json`));
const list = names.length ? names : Object.keys(profiles).flatMap(k=>[k,k+'-oz']);
const results = [];
for (let round=0; round<samples; round++) {
  for (const name of round%2 ? list.toReversed() : list) {
    const root = resolve(dir,name);
    if (!fs.existsSync(`${root}/cad`)) fs.symlinkSync(resolve(base,'dist/cad'),`${root}/cad`);
    const server = await serve(root);
    const {page:p,browser,errors} = await session({noGpu:process.env.NO_GPU==='1'});
    try {
      await p.addInitScript(()=>{
        window.started = 0;
        const instantiate = WebAssembly.instantiateStreaming;
        WebAssembly.instantiateStreaming = async (...args)=>{
          window.started = performance.now();
          const value = await instantiate(...args);
          window.instantiated = performance.now();
          return value;
        };
        new MutationObserver(()=>{
          if (document.querySelector('main') && !window.mounted) window.mounted = performance.now();
        }).observe(document,{subtree:true,childList:true});
        document.addEventListener('input',()=>window.lastInput=performance.now(),true);
      });
      await p.goto(server.root+'/studio/?model=nuc-gauge&debug');
      const sample = async revision => {
        await p.waitForFunction(r=>{
          const e = JSON.parse(document.querySelector('main')?.dataset.engine || 'null');
          return e?.can_export && e.accepted>r &&
            JSON.parse(document.querySelector('section')?.dataset.frame || 'null')?.revision===e.accepted;
        },revision);
        return p.evaluate(()=>{
          const {submitted,revision} = JSON.parse(document.querySelector('section').dataset.frame);
          const {start,received,decode} = JSON.parse(document.querySelector('main').dataset.engine);
          return {revision,ms:submitted-(window.lastInput||0),toDispatch:start-(window.lastInput||0),
            receiptToSubmit:submitted-received,decode};
        });
      };
      const cold = await sample(0);
      const timing = await p.evaluate(()=>({started,instantiated,mounted,instantiateMs:instantiated-started}));
      const device = await diagnostics(p);
      await p.locator('input[name="/clearance"]').fill('0.4');
      const edit = await sample(cold.revision);
      assert.deepEqual(errors,[]);
      results.push({round,name,browser:browser.version(),device,timing,cold,edit});
      console.error(round,name,cold.ms,edit.ms);
    } finally {
      await browser.close();
      server.close();
    }
  }
}
console.log(JSON.stringify(results));
