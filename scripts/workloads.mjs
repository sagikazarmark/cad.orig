// Same request list, fresh solids, one warm process per target. The browser
// imports the release CAD module in a dedicated worker without any UI code.
import {execFileSync} from 'node:child_process';
import {mkdirSync, writeFileSync} from 'node:fs';
import {cpus, platform, release} from 'node:os';
import {chromium} from 'playwright';

const parts = process.argv.includes('--parts');
if (process.argv.length !== (parts ? 3 : 2)) throw Error('usage: node scripts/workloads.mjs [--parts]');
const cadDir = process.env.WORKLOAD_CAD_DIR || 'dist/cad';
const normal = ['nuc7','nuc8','coupon','rack','modify','bin','grid','assembly','vents12','vents48','vents100'];
const cases = parts ? ['enclosure-small','bracket-m4','enclosure-large','bracket-m6']
  .flatMap(name => ['normal','draft','fine'].map(quality => [name,quality,'batch'])) : [
  ...normal.map(name => [name,'normal','batch']),
  ...['rack','vents12','vents48','vents100'].map(name => [name,'normal','sequential']),
  ...['nuc7','rack','vents48'].flatMap(name => ['draft','fine'].map(q => [name,q,'batch'])),
];
const warmup = parts ? ['bad-wall','bad-travel','bad-pitch','enclosure-small']
  .map(name => [name,'normal','batch']) : [
  ['bad-gap','normal','batch'], ['split','normal','batch'],
  ['nuc7','unknown','batch'], ['coupon','normal','batch'], // recovery and warmup
];
const requests = [...warmup, ...cases, ...cases.toReversed(), ...cases];
const result = {
  cpu: cpus()[0].model, os: `${platform()} ${release()}`, node: process.version,
  rust: execFileSync('rustc',['-V'],{encoding:'utf8'}).trim(),
  requests, warmup: 4,
};
const root = parts ? 'out/workloads-parts' : 'out/workloads';
mkdirSync(`${root}/wasm`, {recursive:true});
const lines = execFileSync('target/release/examples/workloads', process.argv.slice(2), {
  input: requests.map(row => row.join(' ')).join('\n')+'\n', encoding:'utf8',
});
result.native = lines.trim().split('\n').map(line => JSON.parse(line));
if (result.native.length !== requests.length) throw Error('incomplete native run');
console.log(`Native: ${result.native.length} samples`);
const browser = await chromium.launch({executablePath:process.env.CHROME});
try {
  result.chromium = browser.version();
  const page = await browser.newPage();
  const origin = 'http://127.0.0.1:8189';
  await page.context().route('**/*', async route => {
    const req = route.request();
    const url = new URL(req.url());
    if (url.origin !== origin) return route.abort();
    const file = url.pathname.slice(1);
    if (!file) return route.fulfill({contentType:'text/html',body:'<!doctype html>'});
    if (file === 'runner.js') return route.fulfill({path:'scripts/workloads-worker.mjs', contentType:'text/javascript'});
    if (['cad_worker.js','cad_worker_bg.wasm'].includes(file)) return route.fulfill({path:`${cadDir}/${file}`});
    if (req.method() === 'POST' && /^\d+\.(step|stl|glb)$/.test(file)) {
      writeFileSync(`${root}/wasm/${file}`,req.postDataBuffer());
      return route.fulfill({body:'ok'});
    }
    return route.abort();
  });
  await page.goto(origin);
  result.wasm = await page.evaluate(rows => new Promise((resolve,reject) => {
    const worker = new Worker('/runner.js', {type:'module'});
    const timeout = setTimeout(() => reject(Error('workload timeout')), 300000);
    worker.onerror = event => reject(Error(event.message));
    worker.onmessage = ({data}) => {
      clearTimeout(timeout);
      worker.terminate();
      if (data.fatal) reject(Error(data.fatal));
      else resolve(data);
    };
    worker.postMessage(rows);
  }), requests);
} finally {
  await browser.close();
}
console.log(`Chromium: ${result.wasm.length} samples`);
writeFileSync(`${root}/runs.json`,JSON.stringify(result,null,2)+'\n');
for (const target of ['native','wasm']) {
  result[target].forEach((row,i) => {
    if (row.error) console.log(target, requests[i], row.error);
    if ((i < 3) !== Boolean(row.error)) process.exitCode = 1;
  });
}
