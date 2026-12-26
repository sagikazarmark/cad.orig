// Delay actual display replies at the worker boundary. No synthetic design data.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const [part,out]=process.argv.slice(2);
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const p=await browser.newPage({viewport:{width:1280,height:800}});
p.setDefaultTimeout(12000);
p.on('dialog',d=>d.accept(d.defaultValue()));
const errors=[];
p.on('pageerror',e=>errors.push(e.message));
await p.addInitScript(()=>{
  Object.defineProperty(navigator,'gpu',{value:undefined});
  window.requests=[];
  window.Worker=class extends Worker{
    constructor(...args){
      super(...args);
      this.addEventListener('message',e=>{
        const d=e.data;
        if(!d.meta||!this.display||JSON.parse(d.meta).kind!=='preview')return;
        if(window.hold){
          window.hold=false;e.stopImmediatePropagation();
          window.release=()=>{delete window.release;this.dispatchEvent(new MessageEvent('message',{data:d}));};
        }
      });
    }
    postMessage(data,...rest){
      if(data.kind==='display-v1')this.display=true;
      requests.push({display:!!this.display,kind:data.kind,revision:data.revision});
      super.postMessage(data,...rest);
    }
  };
});
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const ready=()=>p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
const trial=p.getByText('Temporary draft · display only');
const edit=value=>p.fill('#part-text',value);
const hold=()=>p.evaluate(()=>window.hold=true);
const held=()=>p.waitForFunction(()=>!!window.release);
const deliver=()=>p.evaluate(()=>window.release());
try{
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');await ready();
  await p.locator('#import').setInputFiles(part);
  await p.locator('#row-f13').waitFor();await ready();
  const original=await engine();
  await p.click('#row-p1');await p.click('.inspection-display summary');await p.check('#preview-draft');
  await hold();await edit('152mm');await held();
  for(const s of ['#prepare','#export'])assert(await p.isDisabled(s));
  await edit('153mm');await edit('154mm');await deliver();await trial.waitFor();
  await p.waitForFunction(()=>JSON.parse(document.querySelector('[data-frame]').dataset.frame).bounds[1][0]===77);
  assert.deepEqual((await engine()).manifest.configuration,original.manifest.configuration);
  await edit('width /');await trial.waitFor({state:'hidden'});
  await p.press('#part-text','Escape');await ready();
  assert.equal((await engine()).revision,original.revision);
  await hold();await edit('158mm');await held();
  await p.press('#part-text','Escape');await deliver();await ready();
  await p.waitForTimeout(300);
  assert.equal(await trial.count(),0);
  const before=await p.evaluate(()=>requests.filter(r=>r.kind==='build').length);
  await edit('160mm');await trial.waitFor();
  await p.click('#part-apply');await ready();
  const final=await engine();
  assert.equal(final.revision,original.revision+1);
  assert(Math.abs(final.manifest.parts[0].bounds[1][0]-80)<.0001);
  const log=await p.evaluate(()=>requests);
  assert.equal(log.filter(r=>r.kind==='build').length,before+1);
  assert(!log.some(r=>r.display&&r.kind==='export'));
  assert.deepEqual(errors,[]);
  fs.writeFileSync(out,JSON.stringify({log,initial:original.revision,final:final.revision,errors},null,2));
}finally{await browser.close();server.close();}
