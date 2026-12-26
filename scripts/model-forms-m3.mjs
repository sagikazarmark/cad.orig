// Exercise the experimental envelope in the same display-only host as M2.
import assert from 'node:assert/strict';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {serve,session} from './browser05.mjs';

const dir = process.env.RESULTS;
assert(dir,'Set RESULTS to a fresh directory');
await mkdir(dir);
const source = await readFile('examples/templates/mount.json','utf8');
const plate = JSON.parse(source);
const server = await serve(process.env.DIST || 'dist');
const {page,browser,errors} = await session({noGpu:true});
const report = {browser:browser.version(),bytes:Buffer.byteLength(source),previews:[],rejected:[],errors};
const input = page.locator('input[name="/span"]');
const preset = page.getByRole('combobox',{name:'Preset'});
const raw = page.getByLabel('Template JSON');
const load = page.getByRole('button',{name:'Load template'});
const state = () => page.locator('main').evaluate(el=>JSON.parse(el.dataset.engine));
let last = 0;
async function preview(width,height=50,depth=6,diameter=8) {
  const ready = await page.waitForFunction(last=>{
    const root = document.querySelector('main[data-current="true"]');
    const e = JSON.parse(root?.dataset.engine || 'null');
    const view = JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    return e?.accepted>last && e.accepted===e.revision && view?.revision===e.accepted && e.manifest;
  },last);
  const m = await ready.jsonValue();
  const expected = structuredClone(plate.design);
  for (const [id,value] of Object.entries({width,height,depth,dia:diameter})) {
    expected.parameters.parameters.find(p=>p.id===id).expr.literal.value = value;
  }
  assert.deepEqual(m.configuration,expected);
  const volume = m.parts[0].volume_mm3;
  assert(Math.abs(volume-depth*(width*height-Math.PI*(diameter/2)**2))<1e-5);
  await page.getByText(`${(width-12).toFixed(2)} mm`,{exact:true}).waitFor();
  last=m.revision;
  report.previews.push({revision:last,width,height,depth,diameter,volume});
}
try {
  await page.goto(server.root+'/model-forms-m2/?template&debug');
  await preview(80);
  const requests=[];
  page.on('request',req=>requests.push(req.url()));
  await page.context().setOffline(true);
  await preset.selectOption({label:'Wide'});
  await preview(100);
  await preset.selectOption({label:'Compact'});
  await preview(60,40,4,6);
  await input.fill('201');
  await page.locator('[data-path="/span"] [data-finding="maximum"]').waitFor();
  await input.fill('12');
  await page.locator('[data-path="/span"] [data-finding="sketch.branch"]').waitFor();
  assert.equal((await state()).accepted,last);
  await input.fill('95');
  await preview(95,40,4,6);
  await page.getByText('Review template',{exact:true}).click();
  assert.deepEqual(JSON.parse(await raw.inputValue()),plate);
  const revision = last;
  for (const [label,text,code] of [
    ['future',JSON.stringify({...plate,version:2}),'template.version'],
    ['duplicate',source.replace('"span":100','"span":90,"span":100'),'doc.duplicate'],
    ['formula',source.replace('"parameter":"width"','"parameter":"x"'),'binding.invalid'],
    ['preset',source.replace('"span":100','"span":12'),'sketch.branch'],
    ['unknown',JSON.stringify({...plate,script:'https://example.invalid/'}),'template.invalid'],
    ['range',JSON.stringify({...plate,overrides:{span:201}}),'binding.range'],
  ]) {
    await raw.fill(text);
    await load.click();
    await page.locator(`[role="alert"][data-code="${code}"]`).waitFor();
    assert.equal((await state()).revision,revision);
    assert.equal(Number(await input.inputValue()),95);
    report.rejected.push(label);
  }
  // Change the display label, field order and initial values, leaving the
  // native IDs and the declared identity untouched.
  const variant = structuredClone(plate);
  variant.fields[0].label = 'Rail length';
  variant.fields.reverse();
  variant.overrides = {span:90.5,thickness:7.5};
  await raw.fill(JSON.stringify(variant));
  await load.click();
  await preview(90.5,50,7.5);
  await page.getByLabel('Rail length (mm)',{exact:true}).waitFor();
  assert.equal(await page.locator('.parameter-form input').first().getAttribute('name'),'/diameter');
  assert.equal(await page.locator('[role="alert"]').count(),0);
  await input.press('ArrowUp');
  await preview(91.5,50,7.5);
  await page.screenshot({path:`${dir}/variant.png`});
  await page.locator('.parameter-form').getByText('Reset',{exact:true}).click();
  await preview(80);
  assert.deepEqual(JSON.parse(await page.locator('#overrides').innerText()),{});
  assert.deepEqual(requests,[]);
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('model-forms-m3 PASS',report);
} catch (error) {
  report.failure=String(error);
  console.error(errors,await page.locator('body').innerText());
  throw error;
} finally {
  await writeFile(`${dir}/templates.json`,JSON.stringify(report,null,2)+'\n');
  await browser.close();
  server.close();
}
