import {chromium} from "playwright";
import {createServer} from "node:http";
import {readFileSync, mkdirSync, writeFileSync} from "node:fs";
const worker = `
import init,{cold,experiment,probes} from './m6.js';
let phase="init";
try {
  const wasm=await init();
  phase="cold";
  const size=cold().length;
  postMessage({size});
  onmessage=()=>{
    try {
      phase="probe";
      const probe=JSON.parse(probes());
      phase="experiment";
      const {files,rows}=JSON.parse(experiment(20));
      for (const [name,data] of Object.entries(files))
        postMessage({name,data:new Uint8Array(data).toBase64()});
      postMessage({rows,probe,capacity:wasm.memory.buffer.byteLength});
    } catch(e) {postMessage({error:phase+" "+e.stack})}
  };
} catch(e) {postMessage({error:phase+" "+e.stack})}`;
const server=createServer((req,res)=>{
  const kind={"/":"text/html","/worker.js":"text/javascript","/m6.js":"text/javascript","/m6_bg.wasm":"application/wasm"}[req.url];
  if(!kind) return res.writeHead(404).end();
  res.writeHead(200,{"content-type":kind});
  res.end(req.url==="/" ? '<link rel="icon" href="data:,"><title>M6</title>' : req.url==="/worker.js" ? worker : readFileSync("target/web"+req.url));
});
await new Promise(ok=>server.listen(0,"127.0.0.1",ok));
const browser=await chromium.launch({executablePath:process.env.CHROME});
try {
  mkdirSync("results/wasm",{recursive:true});
  const page=await browser.newPage();
  page.on("console",m=>console.log(m.text().slice(0,400)));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const {files,...result}=await page.evaluate(async()=>{
    const cold_us=[], files={};
    for(let i=0;i<5;i++){
      const t=performance.now(), w=new Worker("/worker.js",{type:"module"});
      const r=await new Promise((ok,fail)=>{
        w.onerror=e=>fail(Error(e.message));
        w.onmessage=({data:m})=>{
          if(m.error) return fail(Error(m.error));
          if(m.name) files[m.name]=m.data;
          if(m.size>84){
            cold_us.push(Math.round(1000*(performance.now()-t)));
            if(i===4) w.postMessage("run"); else ok(null);
          }
          if(m.rows) ok(m);
        };
      });
      w.terminate();
      if(r) return {...r,cold_us,files};
    }
  });
  for(const [name,data] of Object.entries(files)) writeFileSync(`results/wasm/${name}`,Buffer.from(data,"base64"));
  result.chromium=browser.version();
  writeFileSync("results/wasm.json",JSON.stringify(result)+"\n");
  console.log("wasm",result.rows.length,"samples",result.probe);
} finally {
  await browser.close();
  server.close();
}
