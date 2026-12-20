import {webkit} from 'playwright';
import {serve,pixels,ready,frames,diagnostics} from './browser05.mjs';
import fs from 'node:fs';

const root=process.env.RESULTS||'out/test05';
fs.mkdirSync(root,{recursive:true});
const server=await serve();
const browser=await webkit.launch({executablePath:process.env.WEBKIT});
const results={version:browser.version()};
try{
  for(const build of ['webgpu','webgl','auto']){
    const p=await browser.newPage();
    p.setDefaultTimeout(10000);
    const errors=[];
    p.on('pageerror',e=>errors.push(String(e)));
    try {
      await p.goto(`${server.root}/${build}/?cad`);
      await ready(p);
      results[build]={pixels:await pixels(p),frames:await frames(p),adapter:await diagnostics(p),errors};
      if(build==='auto')await p.screenshot({path:root+'/webkit.png'});
    }catch(e){results[build]={error:String(e),errors,text:await p.locator('body').innerText()}}
    finally{await p.close()}
  }
}finally{
  await browser.close();server.close();
  fs.writeFileSync(root+'/webkit.json',JSON.stringify(results,null,2));
}
console.log(results);
