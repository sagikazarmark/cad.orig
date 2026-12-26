// Archived M2 post-bindgen files only. Run in devenv shell after size25.py.
import {readFileSync, readdirSync, writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import assert from 'node:assert/strict';

const root = 'out/size25', out = 'docs/m2.5/evidence/size';
const gzip9 = b => gzipSync(b, {level:9}).length;
const write = (file, data) => writeFileSync(`${out}/${file}.json`, JSON.stringify(data, null, 2)+'\n');
const sections = ['custom','type','import','function','table','memory','global','export',
  'start','element','code','data','dataCount','tag'];

function inspect(b, file) {
  const wasm = new WebAssembly.Module(b);
  const imported = WebAssembly.Module.imports(wasm).filter(x=>x.kind==='function').length;
  const names = [], sizes = [], starts = [], bytes = {header:8}, keep = [];
  let i = 8;
  function uint() {
    let result=0, shift=0;
    for (;;) {
      const byte=b[i++];
      result+=(byte & 127)*2**shift;
      if (byte<128) return result;
      shift+=7;
      assert(shift<35);
    }
  }
  function text() {
    const n=uint();
    return b.toString('utf8',i,i+=n);
  }
  keep.push(b.subarray(0,8));
  while (i<b.length) {
    const start=i, id=uint(), size=uint(), end=i+size;
    const key=id ? sections[id] : text();
    bytes[key]=(bytes[key]||0)+end-start;
    if (key!=='name') keep.push(b.subarray(start,end));
    if (key==='code') {
      const count=uint();
      for (let j=0;j<count;j++) {
        const n=uint();
        sizes.push(n);
        starts.push(i);
        i+=n;
      }
      assert.equal(i,end);
    }
    if (key==='name') {
      while (i<end) {
        const sub=uint(), len=uint(), next=i+len;
        if (sub===1) {
          const count=uint();
          for (let j=0;j<count;j++) names[uint()]=text();
          assert.equal(i,next);
        }
        i=next;
      }
    }
    i=end;
  }
  assert.equal(Object.values(bytes).reduce((a,c)=>a+c),b.length);
  const bodies={}, keywords={}, bigints={}, variants={}, sameName=new Map();
  for (const [k,size] of sizes.entries()) {
    const name=names[imported+k] || '';
    // Rust v0 demangled names: use the first crate path, even for generic wrappers.
    const first=name.match(/([a-zA-Z0-9_]+)\[([a-f0-9]{1,16})\]::/);
    const crate=first?.[1] ||
      (name.startsWith('_Z') ? '(C++ mangled)' : '(other)');
    bodies[crate]=(bodies[crate]||0)+size;
    if (crate==='num_bigint') bigints[first[2]]=(bigints[first[2]]||0)+size;
    if (crate==='jsonschema') {
      const key=name.slice(first.index+first[0].length).match(/^keywords::(\w+)/)?.[1];
      if (key) keywords[key]=(keywords[key]||0)+size;
      if (key==='additional_properties') {
        const backend=name.match(/Compiled<(fancy_regex|regex)\[/)?.[1] || 'other';
        variants[backend]=(variants[backend]||0)+size;
      }
      const stem=name.replace(/\[\d+\]$/,'');
      if (!sameName.has(stem)) sameName.set(stem,[]);
      sameName.get(stem).push({size,body:b.subarray(starts[k],starts[k]+size)});
    }
  }
  const stripped=Buffer.concat(keep);
  assert(WebAssembly.validate(stripped));
  const compressed=gzip9(stripped);
  const families=[...sameName.values()].filter(s=>s.length>1);
  let familyBytes=0, excessBytes=0, identicalBytes=0;
  for (const group of families) {
    const largest=Math.max(...group.map(x=>x.size));
    for (const [i,{body,size}] of group.entries()) {
      familyBytes+=size;
      excessBytes+=size;
      if (group.slice(0,i).some(other=>body.equals(other.body))) identicalBytes+=size;
    }
    excessBytes-=largest;
  }
  const jsonschema=families.length ? {
    keywordBodies:Object.fromEntries(Object.entries(keywords).sort((a,c)=>c[1]-a[1])),
    additionalPropertiesByBackend:variants, repeatedNames:families.length,
    repeatedFamilyBytes:familyBytes, repeatedFamilyBytesExcludingLargest:excessBytes,
    repeatedFamilyByteIdenticalCopies:identicalBytes
  } : undefined;
  return {bytes, functions:sizes.length, gzip9WithoutNames:compressed,
    gzip9NameDelta:file.gzip9-compressed,
    jsonschema, bigintBytesByCrateHash:bigints,
    bodyBytesByFirstCrate:Object.fromEntries(Object.entries(bodies).sort((a,c)=>c[1]-a[1]))};
}

const inventory={}, modules={};
for (const name of readdirSync(`${root}/dist`).sort()) {
  const dir=`${root}/dist/${name}`;
  for (const file of readdirSync(dir,{recursive:true}).sort()) {
    if (!/\.(css|js|html|wasm)$/.test(file)) continue;
    const b=readFileSync(`${dir}/${file}`);
    const asset=inventory[`${name}/${file}`]={bytes:b.length, gzip9:gzip9(b),
      sha256:createHash('sha256').update(b).digest('hex')};
    if (file.endsWith('.wasm')) {
      modules[name]=inspect(b,asset);
      console.log(name,asset.gzip9,modules[name].gzip9NameDelta);
    }
  }
}
write('assets',inventory);
write('sections',modules);
// The worker is built inside the pinned OCCT SDK; record its actual Rust version separately.
const compiler=(target)=>{
  const info=JSON.parse(readFileSync(`out/m25-base/${target}/.rustc_info.json`));
  const version=Object.values(info.outputs).find(entry=>entry.stdout.startsWith('rustc '));
  assert(version);
  return version.stdout.trim();
};
const final=JSON.parse(readFileSync('docs/m2/evidence/perf/final.json')).payload;
const before=JSON.parse(readFileSync('docs/m2/evidence/before/payload.json'));
const same=(a,b)=>a.sha256===b.sha256 && a.bytes===b.bytes && a.gzip9===b.gzip9;
const shipped=Object.entries(inventory).filter(([file])=>/^(studio|cad|forms|auto)\//.test(file));
const deployment={};
for (const name of ['studio','cad','forms','auto']) {
  const files=shipped.filter(([file])=>file.startsWith(`${name}/`));
  deployment[name]={};
  for (const key of ['bytes','gzip9']) deployment[name][key]=files.reduce((sum,[,f])=>sum+f[key],0);
}
write('baseline',{
  host:compiler('target'), worker:compiler('target/worker/target'),
  deployment,
  m1WasmMatches:same(inventory['m1/studio_bg.wasm'],before['studio/studio_bg.wasm']),
  m2Diff:Object.keys({...inventory,...final}).filter(key=>
    /^(studio|cad)\//.test(key) && (!inventory[key] || !final[key] || !same(inventory[key],final[key])))
});
