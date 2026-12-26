import assert from 'node:assert/strict';
import {randomUUID} from 'node:crypto';
import {mkdir, writeFile} from 'node:fs/promises';
import {serve, session} from './browser05.mjs';

const dir = process.env.RESULTS || 'out/model-forms-m1';
await mkdir(dir, {recursive:true});
const server = await serve(process.env.DIST || 'dist');
const {page, browser, errors} = await session({noGpu:true});
const report = {browser:browser.version(), checks:[], errors};
const check = name => report.checks.push(name);
const source = page.getByLabel('Model descriptor');
const button = name => page.getByRole('button', {name, exact:true});
const control = path => page.locator(`.parameter-form [name="${path}"]`);
const status = text => page.locator('output[data-edits]').filter({hasText:new RegExp(`^${text}$`)}).waitFor();
const draft = async () => JSON.parse(await page.locator('pre').textContent());
const edits = async () => Number(await page.locator('output[data-edits]').getAttribute('data-edits'));
const settle = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
const paths = () => page.locator('.parameter-form [data-path]').evaluateAll(nodes => nodes.map(n=>n.dataset.path));

async function load(data, error, expected='Valid') {
  await source.fill(typeof data === 'string' ? data : JSON.stringify(data));
  const previous = await page.locator('.parameter-form').elementHandles();
  await button('Load model').click();
  for (const old of previous) await old.waitForElementState('hidden');
  if (error) {
    await page.locator(`[role=alert][data-code="${error}"]`).waitFor();
    assert.equal(await page.locator('.parameter-form, pre').count(),0);
    return;
  }
  await status(expected);
  await settle();
  assert.equal(await edits(),0,'mount or parent echo emitted an edit');
  assert.deepEqual(await draft(),data.defaults);
  assert.equal(await button('Undo reset').count(),0);
  assert.equal(await page.locator('[data-finding="demo.field"]').count(),0);
}

function model(source, properties, defaults, order=Object.keys(properties)) {
  return {
    identity:{source,id:'plate',revision:'1'}, name:'Plate',description:'Runtime input test',
    schema:{$schema:'https://json-schema.org/draft/2020-12/schema',type:'object',
      properties,required:Object.keys(properties),additionalProperties:false},
    defaults,field_order:order,
  };
}
const a = model('fixture-a',{
  enabled:{type:'boolean'}, holes:{type:'integer',minimum:0},
  width:{type:'number',exclusiveMinimum:0,'x-unit':'mm',default:20}
},{width:120,holes:0,enabled:false},['width','holes','enabled']);
a.presets = [{name:'Narrow',values:{width:80,holes:2,enabled:true}}];
const b = model('fixture-b',{material:{type:'string',enum:['Steel','Brass']}},{material:'Steel'});

try {
  await page.goto(server.root+'/forms/?dynamic');
  await page.getByText('No model loaded').waitFor();
  const start = await page.evaluate(() => performance.timeOrigin);
  const requests = [];
  page.on('request',req=>requests.push(req.url()));
  await load(a);
  assert.deepEqual(await paths(),['/width','/holes','/enabled']);
  const width = page.getByLabel('Width (mm)',{exact:true});
  assert.equal(await width.inputValue(),'120');
  assert.equal(await control('/holes').inputValue(),'0');
  assert.equal(await control('/enabled').isChecked(),false);
  const first = await width.elementHandle();
  await width.focus();
  await width.press('Home');
  await width.press('ArrowRight');
  await width.pressSequentially('34',{delay:40});
  await settle();
  assert.equal((await draft()).width,13420);
  assert(await first.evaluate(n=>n.isConnected && n===document.activeElement && n.selectionStart===3));
  await width.fill('');
  await status('Blocked');
  await width.pressSequentially('123.5',{delay:30});
  await status('Valid');
  assert.equal((await draft()).width,123.5);
  await width.fill('0');
  await status('Invalid');
  await page.locator('[data-path="/width"] [data-finding="exclusiveMinimum"]').waitFor();
  await width.fill('40');
  await status('Valid');
  await button('Simulate field error').click();
  await status('Invalid');
  await width.fill('40.');
  await status('Blocked');
  await width.fill('40');
  await status('Valid');
  assert.equal(await page.locator('[data-finding="demo.field"]').count(),0);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Narrow'});
  await settle();
  assert.deepEqual(await draft(),a.presets[0].values);
  await button('Reset').click();
  await button('Undo reset').click();
  assert.deepEqual(await draft(),a.presets[0].values);
  await button('Reset').click();
  await button('Undo reset').waitFor();
  assert.deepEqual(await draft(),a.defaults);
  check('Order, units, zero, false, numeric draft, exclusive bound, preset, reset and undo');

  await button('Simulate field error').click();
  await status('Invalid');
  await page.locator('[data-path="/width"] [data-finding="demo.field"]').waitFor();
  await load(b);
  assert.deepEqual(await paths(),['/material']);
  assert.equal(await width.count(),0);
  await control('/material').selectOption({label:'Brass'});
  await settle();
  assert.deepEqual(await draft(),{material:'Brass'});
  assert.equal(await edits(),1);
  check('Different source, same name and ID; enum, stale diagnostics, callbacks and undo');

  const revision = model('fixture-b',{label:{type:'string'},count:{type:'integer'}},{label:'AB',count:0});
  revision.identity.revision = '2';
  await load(revision);
  const label = control('/label');
  const original = await label.elementHandle();
  await label.focus();
  await label.press('Home');
  await label.pressSequentially('xy',{delay:40});
  await settle();
  assert.equal((await draft()).label,'xyAB');
  assert(await original.evaluate(n=>n.isConnected && n===document.activeElement && n.selectionStart===2));
  assert.equal(await edits(),2);
  await label.evaluate(node => {
    node.dispatchEvent(new CompositionEvent('compositionstart',{bubbles:true}));
    node.value = '金';
    node.dispatchEvent(new InputEvent('input',{bubbles:true,isComposing:true,data:'金'}));
  });
  await settle();
  assert.equal(await label.inputValue(),'金');
  assert.equal((await draft()).label,'xyAB');
  await label.evaluate(node => node.dispatchEvent(new CompositionEvent('compositionend',{bubbles:true,data:'金'})));
  await settle();
  assert.equal((await draft()).label,'金');
  assert.equal(await edits(),3);
  await button('Simulate field error').click();
  await status('Invalid');
  await label.fill('AB');
  await status('Valid');
  await label.fill('xyAB');
  await settle();
  await status('Valid');
  await button('Simulate field error').click();
  await status('Invalid');
  const reordered = {...revision,defaults:{label:'xyAB',count:0},field_order:['count','label']};
  await load(reordered);
  assert.deepEqual(await paths(),['/count','/label']);
  await control('/count').fill('-');
  await status('Blocked');
  assert.equal((await draft()).count,'-');
  await load(reordered);
  assert.equal(await control('/count').inputValue(),'0');
  await load({...reordered,field_order:['label','count']});
  assert.deepEqual(await paths(),['/label','/count']);
  check('Revision, caret, IME, parent echo, equal JSON with stale findings, identical reload and order-only replacement');

  await load('{','descriptor.json');
  await load({...a,schema:{type:'array'}},'schema.unsupported');
  await load(model('broken',{bad:{$ref:'#/$defs/absent'}},{}),'schema.compile');
  const cycle = model('cycle',{bad:{$ref:'#/$defs/a'}},{});
  cycle.schema.$defs = {a:{$ref:'#/$defs/a'}};
  await load(cycle,'schema.compile');
  await load(model('slider',{bad:{type:'number','x-slider':true,'x-step':0}},{}),'descriptor.invalid');
  await load(model('remote',{bad:{$ref:'https://example.invalid/x'}},{}),'schema.reference');
  await load({...a,defaults:{holes:0,enabled:false}},null,'Invalid');
  await width.fill('45');
  await status('Valid');
  assert.equal((await draft()).width,45);
  await load(a);
  await width.evaluate(node=>node.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowUp',isComposing:true,bubbles:true})));
  await settle();
  assert.equal(await edits(),0);
  await width.fill('12.');
  await status('Blocked');
  await width.pressSequentially('5');
  await status('Valid');
  assert.equal((await draft()).width,12.5);
  const local = model('local',{length:{$ref:'#/$defs/size'}},{length:4});
  local.schema.$defs = {size:{type:'number',minimum:1,'x-step':0.25}};
  await load(local);
  await control('/length').press('ArrowUp');
  await settle();
  assert.equal((await draft()).length,4.25);
  await control('/length').fill('0');
  await status('Invalid');
  await page.locator('[data-path="/length"] [data-finding="minimum"]').waitFor();
  check('Bad JSON, unsupported schema, broken and remote references, omitted required value and recovery');

  const key = 'field/'+randomUUID()+'~mm';
  const pointer = '/'+key.replaceAll('~','~0').replaceAll('/','~1');
  const third = model('fixture-c',{[key]:{type:'number',title:'Length','x-unit':'mm','x-step':0.5}},{[key]:10});
  await load(third);
  const length = page.getByLabel('Length (mm)',{exact:true});
  assert.equal(await length.getAttribute('name'),pointer);
  await length.press('ArrowUp');
  await settle();
  assert.deepEqual(await draft(),{[key]:10.5});
  await button('Simulate field error').click();
  await status('Invalid');
  await length.fill('11');
  await status('Valid');
  assert.deepEqual(await draft(),{[key]:11});
  await page.setViewportSize({width:320,height:680});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await page.screenshot({path:`${dir}/dynamic.png`,fullPage:true});
  assert.equal(await page.evaluate(()=>performance.timeOrigin),start);
  assert.equal(page.workers().length,0);
  assert.deepEqual(requests,[]);
  assert.deepEqual(errors,[]);
  check('Runtime-generated escaped key, keyboard step, diagnostic path, narrow layout, no reload, requests or errors');
  report.pass = true;
  console.log('model-forms-m1 PASS', report);
} catch (error) {
  report.failure = String(error);
  console.error(errors,await page.locator('body').innerText());
  await page.screenshot({path:`${dir}/failure.png`,fullPage:true});
  throw error;
} finally {
  await writeFile(`${dir}/runtime.json`,JSON.stringify(report,null,2)+'\n');
  await browser.close();
  server.close();
}
