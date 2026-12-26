// Exercise the real worker below UI permissions. Keep the synthetic source fixed.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';

const directory = process.argv[2];
assert(directory,'Usage: node scripts/stock7.mjs MANUFACTURING_DIRECTORY');
const generated = file => readFileSync(join(directory,file),'utf8');
const document = file => JSON.parse(generated(file)).documents[0];
// Preserve the CLI's source identity: JS reserialization turns 0.0 into 0 in forks.
const example = name => readFileSync(`examples/${name}.json`,'utf8');
const server = await serve(process.env.DIST || 'dist');
const {page, browser, errors} = await session({noGpu:true});
try {
  await page.route(server.root+'/', route => route.fulfill({contentType:'text/html',body:'<!doctype html>'}));
  await page.goto(server.root+'/');
  await page.evaluate(() => {
    const worker = new Worker('/customizer/engine-worker.js',{type:'module'});
    let request = 0, revision = 0;
    window.call = async (kind, fields) => {
      if (kind === 'build') ++revision;
      const ticket = {epoch:1, request:++request, revision, protocol:1, kind, ...fields};
      let timer;
      const data = await new Promise((resolve,reject) => {
        timer = setTimeout(() => reject(Error('worker timeout')),30000);
        worker.onerror = event => reject(Error(event.message));
        worker.onmessageerror = () => reject(Error('cannot deserialize worker reply'));
        worker.onmessage = event => resolve(event.data);
        worker.postMessage(ticket);
      }).finally(() => clearTimeout(timer));
      // Decode after awaiting the event so malformed replies reject the caller.
      if (data.trap || ['epoch','revision','request'].some(k => ticket[k] !== data[k])) {
        throw Error(data.trap || 'wrong worker ticket');
      }
      const meta = JSON.parse(data.meta);
      if (meta.protocol !== ticket.protocol) throw Error('wrong worker protocol');
      const {bytes} = data;
      if (bytes !== undefined && !(bytes instanceof Uint8Array)) throw Error('invalid worker bytes');
      const stock = meta.kind === 'artifact' && ticket.ext === 'stock' ?
        JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes)) : undefined;
      return {kind:meta.kind,message:meta.message,ext:meta.ext,stock,length:bytes?.byteLength,
        signature:bytes && Array.from(bytes.subarray(0,4))};
    };
  });
  const call = (kind,fields) => page.evaluate(([k,f]) => window.call(k,f),[kind,fields]);
  const artifact = async fields => {
    const reply = await call('export',fields);
    assert.equal(reply.kind,'artifact',reply.message);
    assert.equal(reply.ext,fields.ext);
    assert(reply.length > 0);
    if (['plate','plates','prototype'].includes(fields.ext)) {
      assert.deepEqual(reply.signature,[0x50,0x4b,3,4]); // 3MF and ZIP local file header
    }
    return reply;
  };
  const build = async (name, design) => {
    const preview = await call('build',{design});
    assert.equal(preview.kind,'preview',preview.message);
    assert(preview.length > 0);
    const {stock} = await artifact({ext:'stock'});
    // Same-target comparisons keep the entire decoded stock, including the
    // coordinate basis, instance order and tessellated manufacturing bounds.
    console.log('stock',name,JSON.stringify(stock));
    return stock;
  };
  const reject = async (fields,reason) => {
    const reply = await call('export',fields);
    assert.equal(reply.kind,'error');
    assert.equal(reply.length,undefined);
    if (typeof reason === 'string') assert.equal(reply.message,reason);
    else assert.match(reply.message,reason);
    console.log('rejected:',fields.ext,reply.message);
  };
  assert.equal((await call('start')).kind,'ready');
  const {design,plan} = JSON.parse(example('prepare-small.cadproject')).documents[0];
  const stock = await build('gridfinity',JSON.stringify(design));
  assert.equal(stock.source,plan.source);
  const keys = parts => parts.map(({occurrence,definition,geometry}) => [occurrence,definition,geometry]);
  assert.deepEqual(keys(stock.parts),keys(plan.copies));
  assert(stock.parts.every(p => p.restricted === false));
  const plate = (source,id=1) => ({ext:'plate',part:JSON.stringify([source,id])});
  const plates = source => ({ext:'plates',part:JSON.stringify([source,null])});
  await reject({...plate(plan), revision:0},/Invalid CAD request/);
  await reject(plate(plan,999),/No placed copies/);
  await reject({...plate(plan),ext:'plates'},/Specify one plate or all/);
  const overlap = structuredClone(plan);
  overlap.copies[1].xy = overlap.copies[0].xy;
  await reject(plate(overlap),/collision or insufficient gap/);
  const stale = structuredClone(plan);
  stale.copies[0].geometry = '0'.repeat(64);
  await reject(plate(stale),/Stale geometry/);
  await artifact(plate(plan));
  await artifact(plates(plan));
  const ref = await build('reference',example('reference'));
  assert.deepEqual(ref.parts.map(p => p.definition),['washer']);
  await reject({ext:'stl',part:'fixture'},'reference part cannot be exported: fixture');
  await artifact({ext:'stl',part:'washer'});

  // Keep the fork's own source and use the same fitting 500 mm bed and placements.
  const placed = document('placed-rack.json').plan;
  const fork = document('rack-fork/project.cadproject.json').plan;
  assert.notEqual(fork.source,placed.source);
  assert.deepEqual(keys(fork.copies),keys(placed.copies));
  const transplant = document('transplant.json').plan;
  const approved = document('coupon/project.cadproject.json').plan;
  assert.notEqual(transplant.source,approved.source);
  assert.deepEqual(transplant.copies,approved.copies);
  for (const [name,design,source,count] of [
    ['subrack',example('subrack'),placed,5],
    ['subrack-fork',example('subrack-fork'),{...fork,profile:placed.profile,copies:placed.copies},5],
    ['coupon-fork',generated('coupon-fork.json'),transplant,4],
    ['subrack-coupon',example('subrack-coupon'),approved,4],
  ]) {
    const rack = await build(name,design);
    const coupon = name === 'subrack-coupon';
    assert.equal(rack.coupon,coupon);
    assert.equal(rack.parts.length,count);
    assert(rack.parts.every(p => p.restricted === !coupon));
    assert.equal(rack.source,source.source);
    assert.deepEqual(keys(rack.parts),keys(source.copies));
    assert(source.copies.every(c => c.included && c.plate === 1));
    console.log(name,rack.parts.length,'coupon:',coupon);
    if (!coupon) {
      const reason = source.copies.map(c =>
        `Plate 1 · #${c.id}: Restricted rack study · use Fit coupon`).join('; ');
      await reject(plate(source),reason);
      await reject(plates(source),reason);
      await reject({ext:'prototype'},'No approved prototype plate for this job');
      continue;
    }
    const together = 'Keep exactly the four approved specimens together';
    const excluded = document('excluded.json').plan;
    await reject(plate(excluded),together);
    await reject(plates(excluded),together);
    await reject(plate(document('overlap.json').plan),'Plate 1 · #1 and #4: collision or insufficient gap');
    await reject(plate(document('geometry.json').plan),'Stale geometry · review source');
    await reject({ext:'prototype',part:'key'},'Prototype requires the full specimen');
    for (const fields of [plate(approved),plates(approved),{ext:'prototype'}]) {
      const reply = await artifact(fields);
      console.log('approved:',reply.ext,reply.length,'bytes');
    }
  }
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
  server.close();
}
