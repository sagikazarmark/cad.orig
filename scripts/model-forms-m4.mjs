// Only the downloaded file crosses the boundary between the two profiles.
import assert from 'node:assert/strict';
import {execFileSync,spawnSync} from 'node:child_process';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {serve,session} from './browser05.mjs';

const dir=process.env.RESULTS;
assert(dir,'Set RESULTS to a fresh directory');
await mkdir(dir);
const cli=process.env.CAD || 'target/release/cad';
const cad=(...args)=>JSON.parse(execFileSync(cli,['--json',...args],{encoding:'utf8'}));
const read=async file=>JSON.parse(await readFile(file,'utf8'));
const original=await read('examples/sketch/mount.json');
const server=await serve(process.env.DIST || 'dist');
const report={errors:[],previews:[],offlineRequests:[],rejected:[]};
const template=`${dir}/part.cad-template.json`;
const variant=`${dir}/variant.cad-template.json`;

async function download(button,file) {
  const [result]=await Promise.all([button.page().waitForEvent('download'),button.click()]);
  await result.saveAs(file);
}
async function preview(page,after=0) {
  const handle=await page.waitForFunction(after=>{
    const e=JSON.parse(document.querySelector('main')?.dataset.engine || 'null');
    const view=JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    return e?.can_export && e.accepted>after && e.revision===e.accepted &&
      view?.revision===e.accepted && e.manifest;
  },after);
  return handle.jsonValue();
}
async function profile(run) {
  const {browser,page,errors}=await session({noGpu:true});
  report.browser=browser.version();
  try {
    await run(page);
    assert.deepEqual(errors,[]);
  } catch(e) {
    console.error(errors,await page.locator('body').innerText());
    await page.screenshot({path:`${dir}/failure.png`});
    throw e;
  } finally {
    report.errors.push(...errors);
    await browser.close();
  }
}
async function publish(page) {
  await page.goto(server.root+'/cad-studio/?parts&debug');
  const start=await preview(page);
  assert.equal(await page.locator('#publish-template').count(),0);
  await page.setInputFiles('#import','examples/sketch/mount.json');
  const source=await preview(page,start.revision);
  assert.deepEqual(source.configuration,original);
  const dialog=page.locator('#template-publisher');
  const button=name=>dialog.getByRole('button',{name,exact:true});
  const width=dialog.locator('[data-publish="width"]');
  await page.click('#publish-template');
  await dialog.getByLabel('Template name').fill('Mounting plate');
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'detached'});
  await page.click('#publish-template');
  await dialog.getByLabel('Template name').fill('Mounting plate');
  await dialog.getByLabel('Template ID').fill('mount');
  await dialog.getByLabel('Description').fill('The bore stays 12 mm from the right edge.');
  assert.equal(await dialog.locator('[data-publish="x"]').count(),0);
  for(const key of ['height','width'])await dialog.locator(`[data-publish="${key}"] input[type=checkbox]`).check();
  await button('Move height up').click();
  await width.getByLabel('Label',{exact:true}).fill('Rail length');
  await width.getByLabel('Minimum').fill('10');
  await width.getByLabel('Maximum').fill('70');
  await button('Preview form').click();
  await dialog.getByRole('alert').waitFor();
  await width.getByLabel('Maximum').fill('200');
  await width.getByLabel('Step').fill('1');
  await button('Preview form').click();
  await dialog.getByText('68.00 mm').waitFor();
  const length=dialog.getByLabel('Rail length (mm)',{exact:true});
  await length.fill('12');
  await dialog.locator('[data-path="/width"] [data-finding="sketch.branch"]').waitFor();
  await length.fill('100');
  await dialog.getByText('88.00 mm').waitFor();
  await dialog.getByLabel('Preset name').fill('Wide');
  await button('Add preset').click();
  await button('Remove Wide').waitFor();
  assert(await button('Download template').isDisabled());
  await dialog.getByRole('checkbox').check();
  await dialog.locator('button:enabled').filter({hasText:'Download template'}).waitFor();
  await page.screenshot({path:`${dir}/publisher.png`,animations:'disabled'});
  await download(button('Download template'),template);
  await dialog.waitFor({state:'detached'});
  assert.deepEqual((await preview(page)).configuration,original);
  const wire=await read(template);
  assert.deepEqual(wire.design,original);
  assert.deepEqual(wire.overrides,{});
  assert.deepEqual(wire.fields.map(f=>f.parameter),['height','width']);
  assert.equal(wire.fields[1].label,'Rail length');
  assert.deepEqual(wire.presets,[{name:'Wide',values:{height:50,width:100}}]);
  report.bytes=(await readFile(template)).length;
}

// Independently measure the actual manufacturing meshes. Fit the U center
// using the known V center and widely separated points on the circular rim.
async function measure(file,width) {
  const b=await readFile(file);
  assert.equal(b.length,84+50*b.readUInt32LE(80));
  const rim=[];
  let max=0;
  for(let i=84;i<b.length;i+=50)for(const d of [12,24,36]){
    const x=b.readFloatLE(i+d),y=b.readFloatLE(i+d+4);
    max=Math.max(max,x);
    if(x>0 && x<width && y>0 && y<50)rim.push([x,y]);
  }
  assert.equal(max,width);
  assert(rim.length>12);
  rim.sort((a,b)=>a[0]-b[0]);
  const [u,v]=rim[0],[x,y]=rim.at(-1);
  const center=(x+u)/2+((y-15)**2-(v-15)**2)/(2*(x-u));
  for(const [x,y] of rim)assert(Math.abs(Math.hypot(x-center,y-15)-4)<1e-4);
  assert(Math.abs(width-center-12)<1e-4);
  return {width,center,offset:width-center};
}

async function configure(page) {
  await page.addInitScript(()=>{
    // Intercept only isolated check replies, leaving real application jobs intact.
    window.Worker=class extends Worker {
      constructor(...args) {
        super(...args);
        this.addEventListener('message',e=>{
          const data=e.data;
          if(!this.probe || !data.meta)return;
          const meta=JSON.parse(data.meta);
          if(meta.kind!=='preview')return;
          if(window.failCheck){
            window.failCheck=false;
            data.meta=JSON.stringify({...meta,kind:'modeling',diagnostics:[
              {path:'/history/3/op',code:'test.rejected',message:'Injected check failure',warning:false}]});
          }else if(window.delayCheck){
            window.delayCheck=false;
            e.stopImmediatePropagation();
            window.releaseCheck=()=>this.dispatchEvent(new MessageEvent('message',{data}));
          }
        });
      }
      postMessage(data,...rest){
        if(data.kind==='display-v1')this.probe=true;
        super.postMessage(data,...rest);
      }
    };
  });
  await page.goto(server.root+'/customizer/?debug&model=washer');
  const first=await preview(page);
  const input=key=>page.locator(`.parameter-form input[name="/${key}"]`);
  await input('bore').fill('11');
  await page.locator('[data-path="/bore"] [data-finding="washer.wall"]').waitFor();
  await page.setInputFiles('#import',template);
  await page.getByText('Finish or cancel the current edit before opening a template.').waitFor();
  assert.equal(await input('bore').inputValue(),'11');
  await input('bore').fill('7');
  const washer=await preview(page,first.revision);
  let last=washer.revision;
  const plate=async (width,offset=12)=>{
    const m=await preview(page,last);
    last=m.revision;
    const expected=structuredClone(original);
    expected.parameters.parameters[0].expr.literal.value=width;
    expected.parameters.parameters[3].expr.binary.right.literal.value=offset;
    assert.deepEqual(m.configuration,expected);
    const volume=m.parts[0].volume_mm3;
    assert(Math.abs(volume-6*(width*50-Math.PI*16))<1e-5);
    await page.getByText(`${(width-offset).toFixed(2)} mm`,{exact:true}).waitFor();
    report.previews.push({revision:last,width,offset,volume});
    return m;
  };
  await page.setInputFiles('#import',template);
  await plate(80);
  await page.context().setOffline(true);
  page.on('request',req=>{if(/^https?:/.test(req.url()))report.offlineRequests.push(req.url());});
  assert.equal(await page.locator('#projects,#model,#create').count(),0);
  assert.equal(await page.locator('.parameter-form input').first().getAttribute('name'),'/height');
  assert.equal(await page.locator('.parameter-form input').count(),2);
  await page.locator('#format').selectOption({label:'STL · print mesh'});
  await download(page.locator('#export'),`${dir}/default.stl`);
  report.default=await measure(`${dir}/default.stl`,80);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Wide'});
  const wide=await plate(100);
  await download(page.locator('#export'),`${dir}/wide.stl`);
  report.wide=await measure(`${dir}/wide.stl`,100);
  await download(page.locator('#save'),variant);
  const wire=await read(template);
  assert.deepEqual(await read(variant),{...wire,overrides:{width:100}});
  await page.screenshot({path:`${dir}/customizer.png`});
  await page.click('#prepare');
  await page.click('#arrange');
  await page.locator('#import-check').waitFor();
  if(await page.locator('#accept-import').count())await page.check('#accept-import');
  await page.locator('#export-plate:enabled').waitFor();
  assert.equal(await page.locator('#save-plan').count(),0);
  await page.keyboard.press('Control+s');
  await download(page.locator('#export-plate'),`${dir}/plate.3mf`);
  assert.equal((await readFile(`${dir}/plate.3mf`)).readUInt32LE(0),0x04034b50);
  page.once('dialog',d=>{
    assert.match(d.message(),/Discard unsaved plan changes/);
    return d.accept();
  });
  await page.getByRole('button',{name:'← Design'}).click();
  await input('width').fill('201');
  await page.locator('[data-path="/width"] [data-finding="maximum"]').waitFor();
  for(const id of ['save','prepare','export'])assert(await page.isDisabled('#'+id));
  await input('width').fill('12');
  await page.locator('[data-path="/width"] [data-finding="sketch.branch"]').waitFor();
  await input('width').fill('95');
  await plate(95);
  const open=object=>page.setInputFiles('#import',{name:'new.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(object))});
  for(const [code,object] of [
    ['template.version',{...wire,version:2}],
    ['template.invalid',{...wire,script:'https://example.invalid/'}],
    ['binding.unknown',{...wire,overrides:{x:1}}],
    ['Injected check failure',wire],
  ]){
    if(object===wire)await page.evaluate(()=>window.failCheck=true);
    await open(object);
    await page.locator('[role=alert]').filter({hasText:code}).waitFor();
    assert.equal((await preview(page)).revision,last);
    assert.equal(Number(await input('width').inputValue()),95);
    report.rejected.push(code);
  }
  await page.evaluate(()=>window.delayCheck=true);
  await open(wire);
  await page.waitForFunction(()=>window.releaseCheck!==undefined);
  await input('width').fill('90');
  await plate(90);
  await page.evaluate(()=>window.releaseCheck());
  const changed=structuredClone(wire);
  changed.design.parameters.parameters[3].expr.binary.right.literal.value=15;
  changed.fields[1].label='New length';
  const confirm=accept=>page.once('dialog',dialog=>{
    assert.match(dialog.message(),/Discard template changes/);
    return accept?dialog.accept():dialog.dismiss();
  });
  confirm(false);
  await page.click('#close-template');
  assert.equal(Number(await input('width').inputValue()),90);
  confirm(true);
  await open(changed);
  await plate(80,15);
  await page.getByLabel('New length (mm)',{exact:true}).waitFor();
  await page.setInputFiles('#import',variant);
  const reopened=await plate(100);
  await page.getByLabel('Rail length (mm)',{exact:true}).waitFor();
  assert.deepEqual(reopened.configuration,wide.configuration);
  await page.click('#close-template');
  assert.deepEqual((await preview(page,last)).configuration,washer.configuration);
  assert.deepEqual(report.offlineRequests,[]);
  await page.click('#projects');
  const prompts=['Project name','First document'];
  const answer=d=>{
    assert.equal(d.message(),prompts.shift());
    return d.accept(d.defaultValue());
  };
  page.on('dialog',answer);
  await page.getByRole('button',{name:'New session',exact:true}).click();
  await page.locator('#projects').filter({hasText:'New project'}).waitFor();
  page.off('dialog',answer);
  assert.deepEqual(prompts,[]);
  await page.click('#close-projects');
  const project=await preview(page);
  await page.setInputFiles('#import',variant);
  await page.getByText(/Templates open outside projects/).waitFor();
  assert.equal((await preview(page)).revision,project.revision);
  assert.equal(Number(await input('bore').inputValue()),7);
  report.priorDraftAndProjectPreserved=true;
}

try {
  await profile(publish);
  await profile(configure);
  const descriptor=cad('template','describe',template).descriptor;
  assert.deepEqual(descriptor.field_order,['height','width']);
  assert.equal(cad('template','validate',variant).valid,true);
  const path=`${dir}/overrides.json`;
  for(const [text,code] of [['{"x":30}','binding.unknown'],['{"width":70,"width":90}','doc.duplicate'],['{"width":12}','sketch.branch']]){
    await writeFile(path,text);
    const result=spawnSync(cli,['--json','template','generate',template,'--overrides',path,'--out',`${dir}/invalid`]);
    assert.equal(result.status,1);
    assert.equal(JSON.parse(result.stderr).diagnostics[0].code,code);
  }
  await writeFile(path,'{"width":95}');
  const edited=cad('template','generate',template,'--preset','Wide','--overrides',path,'--out',`${dir}/edited`);
  assert.equal(edited.configuration.parameters.parameters[0].expr.literal.value,95);
  for(const [name,args] of [['preset',[template,'--preset','Wide']],['variant',[variant]]]){
    const out=`${dir}/${name}`;
    const m=cad('template','generate',...args,'--out',out,'--format','step,stl');
    assert.deepEqual(await read(`${out}/variant.cad-template.json`),await read(variant));
    const step=cad('inspect',`${out}/assembly.step`);
    assert.equal(step.solids,1);
    for(const volume of [step.volume_mm3,m.parts[0].volume_mm3])assert(Math.abs(volume-report.previews[1].volume)<1e-5);
    report[name]={...await measure(`${out}/assembly.stl`,100),volume:step.volume_mm3};
  }
  report.pass=true;
  console.log('model-forms-m4 PASS',report);
} catch(e) {
  report.failure=String(e);
  throw e;
} finally {
  await writeFile(`${dir}/summary.json`,JSON.stringify(report,null,2)+'\n');
  server.close();
}
