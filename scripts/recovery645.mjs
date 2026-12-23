// Isolated browser profile. Inject failures at browser APIs only.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args,headless:process.env.HEADED!=='1'});
const p=await browser.newPage({viewport:{width:1280,height:800}});
p.setDefaultTimeout(15000);
const errors=[];
p.on('pageerror',e=>errors.push(String(e)));
const report={version:browser.version(),errors};
const ready=()=>p.waitForFunction(()=>{
  const e=JSON.parse(document.querySelector('main')?.dataset.engine||'{}');
  return e.can_export&&JSON.parse(document.querySelector('[data-frame]')?.dataset.frame||'{}').revision===e.accepted;
});
const menu=()=>p.getByText('View · Quality',{exact:true}).click();
const click=name=>p.getByRole('button',{name,exact:true}).click();
const config=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine).manifest.configuration);
try {
  await p.goto(server.root+'/studio/?parts&debug&model=solid-part');await ready();
  const original=await config();
  await p.click('#fit');await p.keyboard.press('/');
  await p.locator('#find-operation:focus').waitFor();
  await p.keyboard.type('cyl');await p.keyboard.press('Tab');await p.keyboard.press('Enter');
  await p.locator('#dim-diameter').waitFor();await p.press('#dim-diameter','Escape');
  await ready();
  await p.getByLabel('Filter history').fill('size');
  assert.equal(await p.locator('#row-block').count(),0);
  await p.click('#row-size');await p.fill('#part-text','47mm');
  await p.press('#part-text','Escape');await ready();
  assert.deepEqual(await config(),original);
  report.keyboard='search, Tab, Enter, Escape, filter, cancel';
  await menu();await click('High');await p.check('#directional');
  await click('Remember display on device');
  await p.getByText('Display saved on this device').waitFor();
  await p.reload();await ready();await menu();
  assert.equal(await p.inputValue('#resolution'),'1.25');
  assert(await p.isChecked('#msaa'));assert(!await p.isChecked('#directional'));
  await click('Legacy reset');await p.reload();await ready();await menu();
  assert.equal(await p.inputValue('#resolution'),'1');
  assert(!await p.isChecked('#msaa'));
  await p.evaluate(()=>localStorage.setItem('studio.display.1','[100,true,999,null,false,0,false]'));
  await p.reload();await ready();await menu();
  assert.equal(await p.inputValue('#target-budget'),'320');
  await p.evaluate(()=>{Storage.prototype.setItem=()=>{throw new DOMException('full','QuotaExceededError');};});
  await click('Remember display on device');await p.getByText(/Storage unavailable · session only/i).waitFor();
  report.preferences='saved, experimental shadow excluded, reset, invalid, quota';
  await menu();
  report.adapter=await p.locator('.adapter').first().textContent();
  assert.match(report.adapter,/WebGPU \(BrowserWebGpu\)/);
  const retry=async message=>{
    const alert=p.getByRole('alert').filter({hasText:message});
    await alert.waitFor();
    const before=await p.evaluate(()=>JSON.parse(document.querySelector('[data-frame]').dataset.frame));
    assert.deepEqual(await config(),original);
    await alert.getByRole('button',{name:'Retry viewport',exact:true}).click();
    await p.waitForFunction(({revision,submitted})=>{
      const frame=JSON.parse(document.querySelector('[data-frame]').dataset.frame);
      return frame.revision===revision && frame.submitted>submitted;
    },before);
    await alert.waitFor({state:'detached'});
    assert.deepEqual(await config(),original);
  };
  await p.evaluate(()=>{
    const device=document.querySelector('canvas').getContext('webgpu').getConfiguration().device;
    device.dispatchEvent(new GPUUncapturedErrorEvent('uncapturederror',
      {error:new GPUOutOfMemoryError('synthetic allocation failure')}));
  });
  await p.click('#edges');
  await retry(/synthetic allocation failure/);
  await p.evaluate(()=>document.querySelector('canvas').getContext('webgpu').getConfiguration().device.destroy());
  await p.click('#edges');await retry(/device lost/i);
  await p.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
  await p.reload();await ready();
  await p.evaluate(()=>document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
  await retry(/context lost/i);
  await p.reload();await ready();assert.deepEqual(await config(),original);
  report.recovered=['synthetic WebGPU OOM event','destroyed device','WEBGL_lose_context'];
  assert.deepEqual(errors,[]);
  fs.writeFileSync(process.argv[2],JSON.stringify(report,null,2));
}catch(e){console.error(errors,(await p.locator('body').innerText()).slice(-900));throw e;}
finally{await browser.close();server.close();}
