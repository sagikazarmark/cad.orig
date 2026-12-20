import {chromium} from 'playwright';
import {PNG} from 'pngjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const root=process.env.URL||'http://127.0.0.1:8765';
const dir='docs/m0/evidence';
const args=['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--enable-features=Vulkan','--use-vulkan=swiftshader','--use-angle=vulkan','--enable-precise-memory-info'];
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const fixed=process.argv.includes('fixed');
async function cycles(p){
 for(let i=0;i<20;i++){
  const f=await p.evaluate(()=>metrics.frames);
  await p.click('#toggle');await p.waitForSelector('#scene',{state:'detached'});await p.click('#toggle');
  await p.waitForFunction(f=>metrics.frames>f,f);
 }
 assert.equal(await p.evaluate(()=>metrics.mounts-metrics.cleanup),1);
}
async function check(p,name){
 const image=PNG.sync.read(await p.locator('#scene').screenshot());let count=0;
 for(let i=1;i<image.data.length;i+=4)if(image.data[i]>70&&image.data[i]-image.data[i-1]>45)count++;
 assert(count>3000,`blank frame ${name} (${count} teal pixels)`);await p.screenshot({path:`${dir}/${name}.png`});
}
async function settled(p){await p.waitForFunction(()=>window.metrics?.revision&&metrics.frameRevision===metrics.revision&&document.querySelector('#step')?.disabled===false)}
async function startup(p,url){
 const gate=Promise.withResolvers();
 await p.route('**/worker.js',async route=>{await gate.promise;await route.continue()},{times:1});
 await p.goto(url);
 await p.waitForFunction(()=>window.metrics?.mounts===1);
 await p.waitForTimeout(1000);
 assert.equal(await p.evaluate(()=>metrics.frames),0,'drew geometry before CAD was ready');
 assert.equal(await p.isVisible('#scene'),false);
 gate.resolve();await settled(p);
 assert.equal(await p.evaluate(()=>metrics.fixed),undefined);
 await cycles(p);
 assert.equal(await p.evaluate(()=>metrics.fixed),undefined,'fixed frame on live remount');
 await p.goto(url+'?fixed');await p.waitForFunction(()=>window.metrics?.fixed);
 assert(await p.isVisible('#scene'));
 await p.click('#start-cad');await settled(p);
 assert.equal(p.url(),url);
 console.log(url,'PASS delayed CAD, live remounts and fixed → live');
}
async function run(p,build,url,r){
 const session=await p.context().newCDPSession(p);
 await session.send('Network.setCacheDisabled',{cacheDisabled:true});
 for(let i=0;i<5;i++){
  await p.goto(url+'?fixed');await p.waitForFunction(()=>window.metrics?.fixed);
  const fixed=await p.evaluate(()=>metrics.fixed);
  await p.goto(url);await settled(p);
  assert.equal(await p.innerText('#gpu'),'');
  r.startup.push(await p.evaluate(fixed=>{const {ui,worker,live,initialCapacity,bytes}=metrics;return {ui,worker,fixed,live,initialCapacity,bytes}},fixed));
 }
 const network=[];p.on('request',req=>network.push(req.url()));
 r.adapter=await p.evaluate(async()=>{
  if(document.querySelector('header').textContent.includes('WebGPU')){
   const {vendor,architecture,description}= (await navigator.gpu.requestAdapter()).info;
   return {vendor,architecture,description};
  }
  const gl=document.querySelector('#scene').getContext('webgl2');
  return gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL);
 });
 await check(p,build+'-live');
 const canvas=p.locator('#scene');const box=await canvas.boundingBox();
 const x=box.x+box.width*.41,y=box.y+box.height*.68;
 await p.mouse.click(x,y);
 assert.match(await p.innerText('#selection'),/#/);await check(p,build+'-selected');
 await p.mouse.click(box.x+10,box.y+10);assert.equal(await p.innerText('#selection'),'None');
 await p.mouse.down();await p.mouse.move(x,y,{steps:5});await p.mouse.wheel(0,-100);
 await p.fill('#gap','0.4');assert(await p.isDisabled('#step'));await settled(p);
 await p.mouse.move(x+50,y);await p.mouse.up();await p.click('#fit');
 await p.keyboard.down('Shift');await p.mouse.move(x,y);await p.mouse.down();await p.mouse.move(x+40,y+20);await p.mouse.up();await p.keyboard.up('Shift');
 await p.setViewportSize({width:980,height:660});await p.waitForFunction(()=>document.querySelector('#scene').height===462);
 await p.setViewportSize({width:1280,height:800});await p.fill('#gap','-1');assert(await p.isDisabled('#step'));
 await p.click('#reset');await settled(p);
 for(const model of ['nuc7','nuc8']){
  await p.selectOption('#model',model);await settled(p);
  for(const ext of ['step','stl','glb']){
   const [file]=await Promise.all([p.waitForEvent('download'),p.click('#'+ext)]);
   await file.saveAs(`out/${build}/${model}/gauge.${ext}`);r.exports.push({model,...await p.evaluate(()=>metrics.artifact)});
  }
 }
 console.log(build,'exports OK');
 const sample=async label=>{r.memory[label]=await p.evaluate(()=>({ui:uiWasm.memory.buffer.byteLength,worker:metrics.capacity,heap:performance.memory.usedJSHeapSize}))};
 await sample('baseline');
 for(let i=1;i<=100;i++){
  await p.selectOption('#model',i%2?'nuc7':'nuc8');await settled(p);
  if(i===10||i===100)await sample(String(i));
 }
 await cycles(p);await p.click('#toggle');await sample('cleanup');await p.click('#toggle');await p.waitForTimeout(300);
 r.lifecycle=await p.evaluate(()=>[metrics.mounts,metrics.cleanup]);
 for(const model of ['nuc7','nuc8']){
  await p.selectOption('#model',model);await settled(p);
  for(let i=0;i<35;i++){
   await p.fill('#gap',i%2?'0.15':'0.60');await settled(p);
   r.edits.push({model,warmup:i<5,...await p.evaluate(()=>{const m=metrics;return {...m.timings,transfer:m.transfer,upload:m.upload,submit:m.submit,preview:m.last-m.start,debounce:m.start-m.edit}})});
  }
 }
 await p.click('#reset');await settled(p);console.log(build,'edits OK');
 for(const stress of [false,true]){
  await p.evaluate(s=>{window.stress(s);window.fit()},stress);await p.waitForTimeout(300);
  await check(p,build+(stress?'-stress':'-gauge'));
  const scene={stress,triangles:await p.evaluate(()=>metrics.triangles),intervals:[],selection:[]};r.scenes.push(scene);
  scene.idle=await p.evaluate(async()=>{let n=metrics.frames;await new Promise(r=>setTimeout(r,1000));return metrics.frames-n});
  for(let i=0;i<5;i++)scene.selection.push(await p.evaluate(()=>new Promise(resolve=>{
   const c=document.querySelector('#scene'),b=c.getBoundingClientRect();const t=performance.now(),n=metrics.frames;
   c.dispatchEvent(new PointerEvent('pointerdown',{pointerId:1,clientX:b.left+b.width*.41,clientY:b.top+b.height*.68}));
   c.dispatchEvent(new PointerEvent('pointerup',{pointerId:1,clientX:b.left+b.width*.41,clientY:b.top+b.height*.68}));
   function poll(){if(metrics.frames>n)resolve(metrics.last-t);else requestAnimationFrame(poll)}poll();
  })));
  for(let i=0;i<3;i++)scene.intervals.push(await p.evaluate(()=>new Promise(resolve=>{
   const c=document.querySelector('#scene'),times=[],start=performance.now();let prev=0,x=50;
   c.dispatchEvent(new PointerEvent('pointerdown',{pointerId:1,clientX:x}));
   function frame(){if(prev)times.push(metrics.last-prev);prev=metrics.last;
    if(performance.now()-start>10000){c.dispatchEvent(new PointerEvent('pointerup',{pointerId:1}));resolve(times);return}
    c.dispatchEvent(new PointerEvent('pointermove',{pointerId:1,clientX:x+=2}));requestAnimationFrame(frame)}frame();
  })));
 }
 assert.equal(await p.innerText('#gpu'),'');
 r.requests=network.filter(x=>x.startsWith('http'));assert.deepEqual(r.requests,[]);
 await p.click('#retry');await settled(p);await sample('restart');
 r.errors=[];
}
try{for(const build of (process.env.BUILD?[process.env.BUILD]:['a','b'])){
 const p=await browser.newPage({viewport:{width:1280,height:800}});p.setDefaultTimeout(8000);
 const errors=[];p.on('pageerror',e=>{errors.push(String(e));console.log(e)});p.on('console',m=>{if(m.type()==='error'){errors.push(m.text());console.log(m.text())}});
 const url=`${root}/${build}/`;
 if(process.argv.includes('startup'))await startup(p,url);
 else if(fixed){await p.goto(url+'?fixed');await p.waitForFunction(()=>window.metrics?.fixed);await check(p,build+'-fixed');await cycles(p);console.log(await p.evaluate(()=>metrics))}
 else{
 const r={browser:browser.version(),args,startup:[],memory:{},exports:[],edits:[],scenes:[]};
 try{await run(p,build,url,r)}catch(e){errors.push(String(e));console.log(await p.evaluate(()=>[window.metrics,document.body.innerText]));throw e}
 finally{fs.writeFileSync(`${dir}/${build}.json`,JSON.stringify({...r,errors}))}
 }
 assert.deepEqual(errors,[]);await p.close();
}}finally{await browser.close()}
