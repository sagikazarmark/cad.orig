// Package only the two pinned wasm-bindgen targets and their local imports.
// Generate object URLs in dependency order so file:// needs no sibling reads.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {join} from 'node:path';

const root='target/mucad-0.7.1';
const site=join(root,'site');
function include(files,name){
  if(files.get(name)===null)throw Error(`Cyclic µcad asset: ${name}`);
  if(files.has(name))return;
  if(!/^[\w.-]+(?:\/[\w.-]+)*$/.test(name) || name.includes('..'))
    throw Error(`Unsupported µcad asset: ${name}`);
  files.set(name,null);
  const bytes=readFileSync(join(site,name));
  if(name.endsWith('.wasm')){
    files.set(name,{wasm:gzipSync(bytes).toString('base64')});
  }else if(name==='app.css'){
    files.set(name,{css:bytes.toString('utf8')});
  }else if(name==='catalog.mjs'){
    // The catalog contains literal model source. Never rewrite its text.
    files.set(name,{parts:[bytes.toString('utf8')]});
  }else{
    // The pinned glue and the preview use one-line relative imports.
    const source=bytes.toString('utf8');
    const parts=[];
    let start=0;
    const refs=/^(import [^\n;]+ from )'\.\/([^']+)'(?=;)|^( +module_or_path = )new URL\('([\w.-]+\.wasm)', import\.meta\.url\)/gm;
    for(const match of source.matchAll(refs)){
      const asset=match[2] ?? match[4];
      include(files,asset);
      const offset=match.index+(match[1] ?? match[3]).length;
      parts.push(source.slice(start,offset),{asset});
      start=match.index+match[0].length;
    }
    parts.push(source.slice(start));
    files.delete(name); // insert after dependencies
    files.set(name,{parts});
  }
}
function pack(roots,required){
  const files=new Map();
  for(const name of roots)include(files,name);
  for(const name of required){
    if(!files.has(name))throw Error(`Missing µcad dependency: ${name}`);
  }
  return [...files];
}
const payload=JSON.stringify({
  app:pack(['app.css','model-forms-m5.js','provider.mjs'],['bindings.mjs','model-forms-m5_bg.wasm']),
  worker:pack(['mucad-worker.mjs'],['catalog.mjs','bindings.mjs','mucad_wasm_bg.wasm']),
}).replaceAll('<','\\u003c');
const template=readFileSync('scripts/mucad-offline.html','utf8');
const output=join(root,'mucad-preview.html');
writeFileSync(output,template.replace('<!-- ASSETS -->',()=>payload));
console.log(`Private offline preview: ${output}`);
