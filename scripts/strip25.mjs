// Verify wasm-bindgen --remove-name-section by comparing every other byte,
// including exception tables, startup, data, imports, code and exports.
import {readFileSync,writeFileSync,cpSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';

function strip(b) {
  let pos = 8;
  function uint() {
    let value = 0, scale = 1;
    for (let i=0;i<5;i++,scale*=128) {
      const next = b.readUInt8(pos++);
      value += (next & 127)*scale;
      if (next<128) return value;
    }
    throw Error('Bad u32');
  }
  while (pos<b.length) {
    const start = pos;
    const type = b.readUInt8(pos++);
    const size = uint(), end = pos+size;
    assert(end<=b.length);
    if (type===0) {
      const n = uint();
      if (b.toString('utf8',pos,pos+n)==='name') {
        return Buffer.concat([b.subarray(0,start), b.subarray(end)]);
      }
    }
    pos=end;
  }
  throw Error('Expected named control build');
}
const [control,candidate,...assets] = process.argv.slice(2);
assert(assets.length);
const describe = b=>({bytes:b.length,gzip9:gzipSync(b,{level:9}).length,
  sha256:createHash('sha256').update(b).digest('hex')});
const report = {};
for (const name of assets) {
  const raw = readFileSync(`${control}/${name}_bg.wasm`);
  if (process.env.MAKE_VARIANT==='1') {
    // profiles25.py also uses this on the archived M2 Studio.
    const app = name.split('/')[0];
    assert(['customizer','cad-studio','studio'].includes(app));
    assert.equal(name,`${app}/${app}`);
    cpSync(`${control}/${app}`,`${candidate}/${app}`,{recursive:true});
    writeFileSync(`${candidate}/${name}_bg.wasm`,strip(raw));
  }
  const slim = readFileSync(`${candidate}/${name}_bg.wasm`);
  assert(strip(raw).equals(slim),`More than names changed: ${name}`);
  assert(readFileSync(`${control}/${name}.js`).equals(readFileSync(`${candidate}/${name}.js`)));
  report[name] = {named:describe(raw),stripped:describe(slim)};
}
console.log(JSON.stringify(report,null,2));
