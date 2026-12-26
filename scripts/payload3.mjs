// Include only files shipped to browsers, compressed independently.
import {readFileSync, readdirSync} from 'node:fs';
import {gzipSync} from 'node:zlib';

const sizes = {};
for (const app of ['forms','customizer','cad-studio','cad']) {
  const files = {};
  let bytes = 0, gzip9 = 0;
  const root = `${process.argv[2] || 'dist'}/${app}`;
  for (const file of readdirSync(root,{recursive:true}).sort()) {
    if (!/\.(css|js|html|wasm)$/.test(file)) continue;
    const b = readFileSync(`${root}/${file}`);
    files[file] = {bytes:b.length, gzip9:gzipSync(b,{level:9}).length};
    bytes += files[file].bytes;
    gzip9 += files[file].gzip9;
  }
  sizes[app] = {bytes,gzip9,files};
}
console.log(JSON.stringify(sizes,null,2));
