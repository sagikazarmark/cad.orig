// Execute exactly the native case list in a disposable module worker.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from '../../../scripts/browser05.mjs';

const [site, output, cases] = process.argv.slice(2);
const jobs = JSON.parse(readFileSync(cases));
const worker = `
import init, {experiment} from './m9_kernel.js';
const wasm = await init();
postMessage({ready:true});
onmessage = ({data:name}) => {
  const start = performance.now();
  try {
    if (name === 'watchdog') {
      // Simulate a busy kernel call with a bounded series of real builds.
      postMessage({busy:true});
      for (let i=0; i<128; ++i) experiment(${JSON.stringify(jobs.warmup)});
      postMessage({unexpected:true});
      return;
    }
    const bytes = experiment(name);
    const ms = performance.now() - start;
    postMessage({ms, heap:wasm.memory.buffer.byteLength, step:bytes.toBase64()});
  } catch(e) {
    // Rust errors cross this ABI as strings. Traps must fail the test.
    if (typeof e !== 'string') throw e;
    postMessage({refused:e});
  }
};`;
writeFileSync(join(site,'worker.js'), worker, {flag:'wx'});
writeFileSync(join(site,'index.html'), '<link rel="icon" href="data:,">', {flag:'wx'});
const browser = await chromium.launch({executablePath:process.env.CHROME, args});
const server = await serve(site);
try {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  page.on('console', m => { if (m.type()==='error') errors.push(m.text()); });
  await page.goto(server.root);
  const results = await page.evaluate(async jobs => {
    const rows = [];
    for (const sequence of [['watchdog'], jobs.cases]) {
      const start = performance.now();
      const w = new Worker('/worker.js', {type:'module'});
      const message = (timeout=15000) => new Promise((ok,fail) => {
        const timer = setTimeout(()=>ok({timeout:true}),timeout);
        w.onerror = e => { clearTimeout(timer); fail(Error(e.message)); };
        w.onmessage = e => { clearTimeout(timer); ok(e.data); };
      });
      try {
        if (!(await message()).ready) throw Error('worker initialization');
        rows.push({init_ms:performance.now()-start});
        for (const name of sequence) {
          w.postMessage(name);
          const result = await message();
          if (name==='watchdog') {
            if (!result.busy || !(await message(5)).timeout) throw Error('watchdog');
            rows.push({terminated:name});
          } else {
            if (result.timeout) throw Error('timeout '+name);
            rows.push({name,...result});
          }
        }
      } finally { w.terminate(); }
    }
    return rows;
  }, jobs);
  assert.deepEqual(errors, []);
  for (const [i,row] of results.entries()) {
    if (row.step) {
      row.file = `worker-${i}.step`;
      writeFileSync(join(output,row.file),Buffer.from(row.step,'base64'),{flag:'wx'});
      delete row.step;
    }
  }
  writeFileSync(join(output,'worker.json'),
    JSON.stringify({chromium:browser.version(),errors,results},null,2)+'\n',{flag:'wx'});
} finally {
  await browser.close();
  server.close();
}
