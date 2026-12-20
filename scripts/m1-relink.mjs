// Called in the isolated M1-15 directory with the baseline's loopback server.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {serve, session} from './browser05.mjs';

const read = file => readFileSync(file, 'utf8');
function compare(label, original, changed) {
  const marker = "FILE_DESCRIPTION(('Open CASCADE Model')";
  assert(original.startsWith('ISO-10303-21;') && original.includes(marker));
  assert.equal(changed, original.replace(marker, "FILE_DESCRIPTION(('M1 RELINKED Kernel')"));
  console.log(`${label}: ${changed.length} chars; only STEP description changed`);
}

compare('CLI', read('original/gauge.step'), read('changed/gauge.step'));
const {faces, triangles, volume_mm3} = JSON.parse(read('changed.json'));
console.log({faces, triangles, volume_mm3});
writeFileSync('dist/index.html', '<link rel="icon" href="data:,">');
for (const mode of ['original', 'changed']) {
  writeFileSync(`dist/${mode}/probe.js`, `
    import init, {smoke, Job} from './worker.js';
    await init();
    const job = new Job('nuc7', '0.30', 1);
    postMessage([smoke(), job.export('step')]);
    job.free();
  `);
}
const server = await serve();
try {
  const {browser, page, errors} = await session();
  try {
    console.log('Chromium', browser.version());
    await page.goto(server.root);
    const run = mode => page.evaluate(mode => new Promise((resolve, reject) => {
      const worker = new Worker(`/${mode}/probe.js`, {type: 'module'});
      const timeout = setTimeout(() => reject(Error('worker timeout')), 30000);
      worker.onerror = event => reject(Error(event.message));
      worker.onmessage = ({data}) => {
        clearTimeout(timeout);
        worker.terminate();
        resolve(data.map(bytes => new TextDecoder().decode(bytes)));
      };
    }), mode);
    const original = await run('original');
    const changed = await run('changed');
    compare('worker smoke', original[0], changed[0]);
    compare('worker Job', original[1], changed[1]);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
} finally {
  server.close();
}
