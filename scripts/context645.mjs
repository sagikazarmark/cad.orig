// Fault injection at display worker boundaries only. Assembly comes from
// the browser attachment tour, including the real pattern member identity.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const [out,part]=process.argv.slice(2);
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const p=await browser.newPage({viewport:{width:1280,height:800}});
p.setDefaultTimeout(20000);
const errors=[];
p.on('pageerror',e=>errors.push(String(e)));
p.on('dialog',d=>d.accept(d.defaultValue()));
await p.addInitScript(()=>{
  Object.defineProperty(navigator,'gpu',{value:undefined});
  window.builds=window.exports=0;
  window.Worker=class extends Worker{
    constructor(...args){
      super(...args);
      this.addEventListener('message',e=>{
        const d=e.data;
        if(!this.display||!window.fault||JSON.parse(d.meta).kind!=='preview')return;
        e.stopImmediatePropagation();
        const mode=window.fault;
        window.fault=null;
        const send=data=>this.dispatchEvent(new MessageEvent('message',{data}));
        if(mode==='delay')window.release=()=>{delete window.release;send(d);};
        if(mode==='trap')send({...d,trap:'synthetic'});
      });
    }
    postMessage(d,...args){
      if(d.kind==='display-v1')this.display=true;
      if(d.kind==='build')builds++;
      if(d.kind==='export')exports++;
      super.postMessage(d,...args);
    }
  };
});
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const ready=()=>p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
const edit=async value=>{
  await p.click('#edit-component');
  await p.click('#shared-edit');
  await p.fill('#component-p1',value);
};
const checkBlocked=async()=>{
  assert(!(await engine()).can_export);
  for(const id of ['save','prepare','export','bundle'])assert(await p.isDisabled('#'+id),id);
};
try{
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');await ready();
  await p.setInputFiles('#import',part);await p.locator('#edit-component:enabled').waitFor();
  await p.click('[data-instance="item-1"]');await ready();
  await p.getByRole('button',{name:'Duplicate',exact:true}).click();
  await p.click('#confirm-insert:enabled');
  await ready();await p.click('[data-instance="item-1"]');
  const before=await engine();
  const initial=await p.evaluate(()=>builds);
  for(const scope of ['shared','fork']){
    await p.click('#edit-component');await p.click('#'+scope+'-edit');
    await p.getByLabel(/^count_x3 ·/).fill('1');
    await p.click('#preview-component');await p.getByText(/assembly.anchor/).first().waitFor();
    await checkBlocked();
    await p.click('#cancel-component');await ready();
  }
  for(const fault of ['delay','trap']){
    await edit('142mm');
    await p.evaluate(f=>window.fault=f,fault);
    await p.click('#preview-component');
    if(fault==='delay')await p.waitForFunction(()=>!!window.release);
    else await p.getByText(/World preview.*(trap|crash|synthetic)/i).waitFor();
    await checkBlocked();assert(await p.isDisabled('#confirm-component'));
    await p.keyboard.press('Escape');await ready();
    if(fault==='delay')await p.evaluate(()=>window.release());
    assert.deepEqual((await engine()).manifest.configuration,before.manifest.configuration);
  }
  assert.deepEqual(await p.evaluate(()=>[builds,exports]),[initial,0]);
  await edit('146mm');await p.click('#preview-component');
  await p.locator('#confirm-component:enabled').waitFor();await checkBlocked();
  await p.click('#confirm-component');await ready();
  const after=await engine();
  assert.equal(after.revision,before.revision+1);
  assert.equal(await p.evaluate(()=>builds),initial+1);
  assert.deepEqual(after.manifest.instances[0].pose.translation,[85,30,-1]);
  await p.getByRole('button',{name:'Undo',exact:true}).click();await ready();
  assert.deepEqual((await engine()).manifest.configuration,before.manifest.configuration);
  assert.deepEqual(errors,[]);
  fs.writeFileSync(out,JSON.stringify({errors,initial:before.revision,final:after.revision,
    shrink:['shared','fork'],cancel:'delayed reply',trap:'synthetic',child:after.manifest.instances[0].pose}));
}catch(e){console.error(errors,(await p.locator('body').innerText()).slice(0,600));throw e;}
finally{await browser.close();server.close();}
