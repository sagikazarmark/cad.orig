// Only run after following docs/m2/authoring.md in a disposable tree.
import {serve,session} from './browser05.mjs';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const dir='out/tutorial';
await mkdir(dir,{recursive:true});
const server=await serve();
const {page,browser,errors}=await session({noGpu:true});
try {
  await page.goto(server.root+'/customizer/?model=assembly&debug');
  await page.waitForSelector('#export:enabled');
  await page.getByRole('button',{name:'+ Square foot',exact:true}).click();
  const side=page.getByLabel('Side (mm)',{exact:true});
  assert.equal(Number(await side.inputValue()),10);
  const control=await side.evaluate(el=>{
    const s=getComputedStyle(el);
    el.scrollIntoView({block:'center'});
    return {height:s.height,radius:s.borderRadius,border:s.borderTopStyle,name:el.name};
  });
  assert(parseFloat(control.height)>=28 && parseFloat(control.radius)>0 && control.border==='solid');
  await side.fill('4');
  await page.waitForSelector('[data-finding="value.range"]');
  assert(await page.isDisabled('#export'));
  await side.fill('12');
  await page.waitForFunction(()=>{
    const e=JSON.parse(document.querySelector('main').dataset.engine);
    return e.can_export && e.manifest.parts.at(-1).volume_mm3>431;
  });
  const m=await page.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine).manifest);
  const part=m.parts.at(-1);
  assert(Math.abs(part.volume_mm3-432)<1e-6);
  assert.equal(m.configuration.parameters.definitions.at(-1).component.model,'pad');
  await page.screenshot({path:`${dir}/pad.png`});
  const [file]=await Promise.all([page.waitForEvent('download'),page.click('#save')]);
  await file.saveAs(`${dir}/design.json`);
  assert.deepEqual(errors,[]);
  await writeFile(`${dir}/result.json`,JSON.stringify({browser:browser.version(),control,part,errors},null,2)+'\n');
} finally {
  await browser.close();
  server.close();
}
