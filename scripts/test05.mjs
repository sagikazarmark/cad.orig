import {serve,session,ready,frames,diagnostics,pixels} from './browser05.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const smoke=process.argv[2]==='--smoke';
const dir=process.env.RESULTS||(smoke?'out/viewport-smoke':'out/test05');
fs.mkdirSync(dir,{recursive:true});
const server=await serve();
const tests=[];
async function exercise(build,opts,fn) {
  const {browser,page:p,errors}=await session(opts);
  const test={build,opts,browser:browser.version(),errors};
  tests.push(test);
  try {
    await fn(p,server.root+'/'+build+'/',test);
    assert.deepEqual(errors,[]);
    test.pass=true;
    console.log(build,opts,'PASS',test.diagnostics);
  } catch(e) {
    test.failure=String(e);
    console.error(build,opts,e,errors,await p.locator('body').innerText().catch(()=>'?'));
    process.exitCode=1;
  } finally {
    await browser.close();
    fs.writeFileSync(`${dir}/browser.json`,JSON.stringify(tests,null,2));
  }
}
const button=(p,name)=>p.getByRole('button',{name,exact:true}).first();
async function click(p,point,index=0) {
  const c=await p.locator('canvas').nth(index).boundingBox();
  await p.mouse.click(c.x+c.width*point[0],c.y+c.height*point[1]);
}
const changed=(p,n)=>p.waitForFunction(n=>JSON.parse(document.querySelector('section').dataset.frame).frames>n,n);
async function mesh(p,url,test) {
  await p.goto(url+'?mesh');await ready(p);
  assert.equal(p.workers().length,0);
  test.diagnostics=await diagnostics(p);
  if(test.opts.noGpu)assert(!test.diagnostics.navigatorGPU);
  const expectGL=test.opts.noGpu||test.opts.nullAdapter||test.opts.rejectDevice||test.build==='webgl';
  assert.equal(await p.evaluate(()=>!!window.testGPU),!expectGL);
  const {point}=await pixels(p);
  await click(p,point);
  await p.waitForFunction(()=>document.querySelector('.selection').textContent.includes('Face'));
  // Resize can have already produced frame two before the click. The
  // selection readout changes before the renderer submits its highlight.
  const picked=await (await p.waitForFunction(()=>{
    const frame=JSON.parse(document.querySelector('section').dataset.frame);
    return frame.hit && frame;
  })).jsonValue();
  assert(picked.hit && picked.pickMs!=null);
  assert((await pixels(p)).orange>250);
  await p.screenshot({path:`${dir}/${test.build}${expectGL?'-gl':''}.png`});
  await click(p,[.01,.01]);
  await changed(p,picked.frames);
  assert.equal((await frames(p))[0].hit,null);
  for(const name of ['Perspective','Side','Top','Front','Fit','Reset','Shaded','Edges']){
    const [{frames:n}]=await frames(p);
    await button(p,name).click();await changed(p,n);
    await pixels(p);
  }
  const c=await p.locator('canvas').boundingBox();
  await p.mouse.move(c.x+220,c.y+110);
  await p.keyboard.down('Shift');await p.mouse.down();
  await p.mouse.move(c.x+250,c.y+140,{steps:5});await p.mouse.up();await p.keyboard.up('Shift');
  await p.mouse.wheel(0,-95);
  // Change viewport and DPR together. A preceding Playwright resize issues
  // a competing metrics override and can leave only the DPR=1 resize event.
  const cdp=await p.context().newCDPSession(p);
  await cdp.send('Emulation.setDeviceMetricsOverride',{width:980,height:660,deviceScaleFactor:1.5,mobile:false});
  await p.waitForFunction(()=>innerWidth===980 && innerHeight===660 &&
    Math.abs(devicePixelRatio-1.5)<1e-6 && Math.abs(document.querySelector('canvas').height-660*.68*1.5)<2);
  test.resized=await diagnostics(p);
  assert.equal((await frames(p))[0].uploads,1);
  const fixture='M0-rust-cad-dioxus/fixtures/nuc-v2/NUC7-v2-gauge.stl';
  if(fs.existsSync(fixture)) {
    await p.locator('input').setInputFiles(fixture);
    await p.waitForFunction(()=>JSON.parse(document.querySelector('section').dataset.frame).triangles>100);
    await pixels(p);
    test.stl=true;
  }
}
async function checkHome(p,i,initial){
  const section=p.locator('section').nth(i);
  const canvas=section.locator('canvas');
  for(const reset of ['Home','Reset']){
    await canvas.press('ArrowRight');
    await p.waitForFunction(({i,initial})=>JSON.parse(document.querySelectorAll('section')[i].dataset.frame).pose!==initial,{i,initial});
    if(reset==='Home')await canvas.press('Home');
    else await section.getByRole('button',{name:'Reset',exact:true}).click();
    await p.waitForFunction(({i,initial})=>JSON.parse(document.querySelectorAll('section')[i].dataset.frame).pose===initial,{i,initial});
  }
}
async function linkedViews(p,url,test){
  await p.goto(url+'?multi');await ready(p,3);
  test.diagnostics=await diagnostics(p);
  if(test.opts.noGpu)assert.match(test.diagnostics.backend,/^WebGL2 .*fallback after WebGPU/);
  assert.equal(p.workers().length,0);
  const start=await frames(p);
  for(const i of [1,2])await checkHome(p,i,start[i].pose);
  const {point}=await pixels(p);
  await click(p,point);
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(s=>JSON.parse(s.dataset.frame).hit));
  const hits=await frames(p);
  assert.equal(hits.length,3);
  assert(hits.every(f=>JSON.stringify(f.hit)===JSON.stringify(hits[0].hit)&&f.uploads===1));
  assert.match(await p.locator('.selection').innerText(),/^Face /);
  await p.screenshot({path:`${dir}/multi.png`});
  await p.mouse.down();await p.mouse.move(350,150,{steps:10});await p.mouse.up();
  await changed(p,hits[0].frames);
  const moved=await frames(p);
  assert.notEqual(start[0].pose,moved[0].pose);
  for(const i of [1,2])assert.equal(moved[i].pose,start[i].pose);
  await button(p,'Change spacing').click();
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(s=>JSON.parse(s.dataset.frame).revision===2));
  const updated=await frames(p);
  assert.equal(updated.length,3);
  assert(updated.every(f=>!f.hit&&f.uploads===2));
  assert.equal(await p.locator('.selection').innerText(),'None');
  return moved;
}
async function multi(p,url,test){
  const moved=await linkedViews(p,url,test);
  await button(p,'Change spacing').click();
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(s=>JSON.parse(s.dataset.frame).revision===1));
  assert((await frames(p)).every(f=>!f.hit));
  assert.equal(await p.locator('.selection').innerText(),'None');
  await button(p,'Unlink selection').click();
  await click(p,(await pixels(p,1)).point,1);
  await p.waitForFunction(()=>JSON.parse(document.querySelectorAll('section')[1].dataset.frame).hit);
  assert.equal((await frames(p))[0].hit,null);
  await click(p,(await pixels(p,2)).point,2);
  await p.waitForFunction(()=>JSON.parse(document.querySelectorAll('section')[2].dataset.frame).hit);
  await button(p,'Unmount top').click();
  await p.waitForFunction(()=>document.querySelectorAll('section').length===2);
  await button(p,'Link selection').click();
  for(const revision of [2,1]){
    await button(p,'Change spacing').click();
    await p.waitForFunction(rev=>[...document.querySelectorAll('section')].every(s=>JSON.parse(s.dataset.frame).revision===rev),revision);
  }
  const count=(await frames(p))[1].frames;
  await button(p,'Unlink selection').click();
  await p.waitForFunction(n=>JSON.parse(document.querySelectorAll('section')[1].dataset.frame).frames>n,count);
  await button(p,'Mount top').click();await ready(p,3);
  assert.equal((await frames(p))[2].revision,1);
  assert((await frames(p)).every(f=>!f.hit));
  await button(p,'Hide blue').click();
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(s=>JSON.parse(s.dataset.frame).triangles===12));
  await button(p,'Show blue').click();
  await button(p,'Select parts').click();
  for(let i=0;i<20;i++) {
    await button(p,'Unmount top').click();
    assert.equal(await p.locator('canvas').count(),2);
    await button(p,'Mount top').click();await ready(p,3);
  }
  test.cycles=20;
  test.frames=await frames(p);
  assert.equal(test.frames[0].pose,moved[0].pose);
  await p.waitForTimeout(1000);
  assert.deepEqual(await frames(p),test.frames);
}
async function cad(p,url,test) {
  const settled=()=>button(p,'STEP').evaluate(el=>!el.disabled);
  const readyCAD=()=>p.waitForFunction(()=>[...document.querySelectorAll('button')].some(b=>b.innerText==='STEP'&&!b.disabled));
  await p.goto(url+'?cad');await readyCAD();
  if(test.opts.noGpu) {
    await p.waitForSelector('[role=alert]');
    test.gpuError=await p.locator('[role=alert]').innerText();
  } else {
    await ready(p);test.diagnostics=await diagnostics(p);
    const before=await pixels(p);
    await click(p,before.point);
    await p.waitForFunction(()=>JSON.parse(document.querySelector('section').dataset.frame).hit);
    await p.screenshot({path:`${dir}/live-selected.png`});
    const after=await frames(p);
    assert.equal(after[0].uploads,1);
    await button(p,'Shaded').click();
    await changed(p,after[0].frames);
    await p.screenshot({path:`${dir}/live-shaded.png`});
  }
  const input=p.locator('[name=gap]');
  const old=await p.innerText('.dimensions');
  await input.fill('-1');await p.waitForTimeout(200);
  assert(!await settled());assert.equal(await p.innerText('.dimensions'),old);
  if(!test.opts.noGpu){
    assert.match(await p.innerText('.selection'),/^Face /);
    await button(p,'Unmount').click();
    await p.locator('canvas').waitFor({state:'detached'});
  }
  await input.fill('0.4');await input.fill('0.6');await readyCAD();
  assert.match(await p.innerText('.dimensions'),/124.20/);
  if(!test.opts.noGpu){
    await p.waitForFunction(()=>document.querySelector('.selection').innerText==='None');
    await button(p,'Mount').click();await ready(p);
    assert.equal((await frames(p))[0].hit,null);
  }
  await button(p,'Reset inputs').click();await readyCAD();
  for(const model of ['nuc7','nuc8']) {
    if(model==='nuc8')await p.selectOption('[name=model]',model);
    await readyCAD();
    assert((await p.innerText('.dimensions')).includes(model==='nuc7'?'123.60':'125.60'));
    for(const format of ['STEP','STL','GLB']){
      const [file]=await Promise.all([p.waitForEvent('download'),button(p,format).click()]);
      await file.saveAs(`out/${test.build}05/${model}/gauge.${format.toLowerCase()}`);
    }
  }
  test.exports=6;
  if(!test.opts.noGpu){
    await click(p,(await pixels(p)).point);
    await p.waitForFunction(()=>JSON.parse(document.querySelector('section').dataset.frame).hit);
  }
  await button(p,'Restart CAD').click();await readyCAD();
  if(!test.opts.noGpu)await p.waitForFunction(()=>document.querySelector('.selection').innerText==='None'&&
    JSON.parse(document.querySelector('section').dataset.frame).hit===null);
  test.engine=JSON.parse(await p.locator('[data-engine]').getAttribute('data-engine'));
  if(!test.opts.noGpu){
    await p.goto(url+'?bench&gauges');await ready(p);
    const [{revision,pose}]=await frames(p);
    await checkHome(p,0,pose);
    test.gaugesHome=pose;
    await click(p,(await pixels(p)).point);
    await p.waitForFunction(()=>JSON.parse(document.querySelector('section').dataset.frame).hit);
    assert.match(await p.innerText('.selection'),/^Face /);
    await button(p,'Restart CAD').click();
    await p.waitForFunction(old=>{
      const current=JSON.parse(document.querySelector('section').dataset.frame);
      return current.revision>old&&current.hit===null&&document.querySelector('.selection').innerText==='None';
    },revision);
    test.gaugesRestart=true;
  }
}
async function lostDevice(p,url,test) {
  await p.goto(url+'?cad');await ready(p);
  test.diagnostics=await diagnostics(p);
  const [before]=await frames(p);
  await p.evaluate(async()=>{
    const device=document.querySelector('canvas').getContext('webgpu').getConfiguration().device;
    device.destroy();
    await device.lost;
  });
  await button(p,'Fit').click();
  test.deviceLoss=await p.locator('[role=alert]').innerText();
  assert.match(test.deviceLoss,/WebGPU device lost/);
  assert(await button(p,'STEP').isEnabled());
  await button(p,'Unmount').click();
  await button(p,'Mount').click();await ready(p);
  assert.equal((await frames(p))[0].revision,before.revision);
  await pixels(p);
}
async function sample(p,url,test) {
  await p.goto(url+'?bench');await ready(p);
  const [file]=await Promise.all([p.waitForEvent('download'),p.getByText('Save frame sample').click()]);
  test.sample=JSON.parse(fs.readFileSync(await file.path(),'utf8'));
  assert.equal(test.sample.frame.triangles,2048);
  assert(test.sample.frame.totalBytes>0);
}
async function unavailable(p,url,test){
  await p.addInitScript(()=>{
    const get=HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext=function(name,...args){
      return name==='webgl2'?null:get.call(this,name,...args);
    };
  });
  await p.goto(url+'?cad');
  test.alert=await p.locator('[role=alert]').innerText();
  assert.match(test.alert,/WebGL2 unavailable/);
  assert.match(test.alert,/navigator.gpu missing/);
  await p.waitForFunction(()=>JSON.parse(document.querySelector('[data-engine]').dataset.engine).can_export);
  assert(await button(p,'STEP').isEnabled());
}
async function suite(){
  if(smoke)return exercise('auto',{noGpu:true},linkedViews);
  for(const build of ['webgl','webgpu','auto'])await exercise(build,{noGpu:build==='webgl'},mesh);
  await exercise('auto',{noGpu:true},mesh);
  await exercise('auto',{nullAdapter:true},mesh);
  await exercise('auto',{rejectDevice:true},async(p,url,test)=>{
    await p.addInitScript(()=>{
      GPUAdapter.prototype.requestDevice=async()=>{throw new Error('injected device failure')};
    });
    await mesh(p,url,test);
    assert.match(test.diagnostics.backend,/fallback after WebGPU: device:/);
  });
  await exercise('auto',{noGpu:true,noGl:true},unavailable);
  await exercise('auto',{},multi);
  await exercise('auto',{},cad);
  await exercise('webgpu',{noGpu:true},cad);
  await exercise('webgpu',{},lostDevice);
  await exercise('auto',{noGpu:true},sample);
}
try{await suite()}finally{server.close()}
