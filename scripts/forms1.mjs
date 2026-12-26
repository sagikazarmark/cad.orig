import assert from 'node:assert/strict';
import {mkdir, writeFile} from 'node:fs/promises';
import {serve, session} from './browser05.mjs';

const dir = process.env.RESULTS || 'out/forms1';
await mkdir(dir, {recursive:true});
const server = await serve(process.env.DIST || 'dist');
const {browser,page,errors} = await session({noGpu:true});
const report = {browser: browser.version(), route:'/forms/', checks:[], errors};
const check = name => report.checks.push(name);
const control = name => page.locator(`.parameter-form [name="/${name}"]`);
const role = (role,name) => page.getByRole(role,{name,exact:true});
const button = name => role('button', name);
const read = async () => JSON.parse(await page.locator('pre').innerText()).parameters;
const expect = async (path,want) => {
  await page.waitForFunction(([path,want]) => {
    const data = JSON.parse(document.querySelector('pre').textContent).parameters;
    return path.split('/').reduce((value,k) => value?.[k], data) === want;
  }, [path,want]);
};
async function valid(want) {
  await page.locator(`output[data-valid="${want}"]`).waitFor();
}
async function noOverflow() {
  const width = await page.locator('.parameter-form').evaluate(node => ({
    client:node.clientWidth, scroll:node.scrollWidth, page:document.body.scrollWidth, window:innerWidth
  }));
  assert(width.scroll <= width.client && width.page <= width.window, JSON.stringify(width));
  return width;
}

try {
  await page.goto(server.root + report.route);
  await valid(true);
  const initial = await read();
  assert.equal(initial.tempo,96);
  assert.equal(page.workers().length,0);
  assert.equal(await page.locator('canvas').count(),0);
  report.desktop = await noOverflow();
  await page.screenshot({path:`${dir}/desktop.png`, fullPage:true});
  check('Standalone defaults, no GPU or worker');

  const tempo = control('tempo');
  for (const draft of ['', '-', '1e', '96.']) {
    await tempo.fill(draft);
    await expect('tempo', draft);
    await valid(false);
    assert.equal(await tempo.inputValue(), draft);
    assert.equal(await tempo.getAttribute('aria-invalid'),'true');
    assert(await page.locator('[data-path="/tempo"] [data-blocking=true]').first().isVisible());
  }
  await tempo.pressSequentially('05');
  await expect('tempo',96.05);
  await valid(true);
  await tempo.fill('221');
  await valid(false);
  // Schemaform owns bounds in the current adapter (live.rs suppresses the
  // duplicate value.range). Check the blocking finding against this field.
  await page.locator('[data-path="/tempo"] [data-finding="maximum"][data-blocking=true]').first().waitFor();
  assert.equal(await tempo.getAttribute('aria-invalid'),'true');
  await tempo.fill('181');
  await valid(true);
  await page.locator('[data-finding="tempo.fast"]').first().waitFor();
  await tempo.fill('96');
  await expect('tempo',96);
  await tempo.press('Tab');
  const slider = role('slider','Tempo slider');
  assert(await slider.evaluate(input => document.activeElement === input));
  await slider.press('ArrowRight');
  await expect('tempo',96.5);
  assert.equal(await tempo.inputValue(),'96.5');
  await tempo.press('ArrowDown');
  await expect('tempo',96);
  await control('rounds').fill('2.5');
  await expect('rounds','2.5');
  await valid(false);
  await control('rounds').fill('3');
  await valid(true);
  check('Partial drafts, fractional typing, integer, bounds, warning, keyboard slider and repair');

  await control('sound').selectOption({label:'Woodblock'});
  await expect('sound','Woodblock');
  await control('metronome').press('Space');
  await control('sound').waitFor({state:'detached'});
  assert.equal((await read()).sound,'Woodblock');
  assert(await tempo.isDisabled() && await slider.isDisabled());
  const enable = button('Add Count in');
  assert(await control('count_in/beats').isHidden());
  await enable.press('Space');
  assert(await control('count_in/beats').isVisible());
  await valid(false);
  await page.locator('[data-finding="count.silent"]').first().waitFor();
  await control('metronome').check();
  await valid(true);
  assert(await tempo.isEnabled() && await slider.isEnabled());
  assert.equal(await tempo.inputValue(),'96');
  check('Conditional numeric field and slider disabled together; value retained');
  assert.equal(await control('sound').locator(':checked').textContent(),'Woodblock');
  await control('count_in/beats').fill('4');
  await control('count_in/accent').check();
  await expect('count_in/accent',true);
  assert.deepEqual((await read()).count_in,{beats:4,accent:true});
  await button('Clear Count in').click();
  await expect('count_in',null);
  assert(await control('count_in/beats').isHidden());
  await button('Remove Count in').click();
  await page.waitForFunction(() => !('count_in' in JSON.parse(document.querySelector('pre').textContent).parameters));
  assert(await enable.isVisible());
  check('Enum, conditional retention, optional object, semantic error and keyboard toggles');

  await button('Add Exercises item').click();
  await valid(false);
  await page.locator('[data-path="/exercises/1/name"] [data-blocking=true]').first().waitFor();
  await control('exercises/1/name').fill('Arpeggios');
  await control('exercises/1/duration').fill('8');
  await valid(true);
  const second = await page.locator('[data-array-item]').nth(1).elementHandle();
  await control('exercises/1/duration').fill('8.');
  await valid(false);
  await button('Move Exercises item at position 2 up').press('Enter');
  await expect('exercises/0/name','Arpeggios');
  await expect('exercises/0/duration','8.');
  await valid(false);
  assert(await second.evaluate(row => row === document.querySelector('[data-array-item]')));
  assert.equal(await control('exercises/0/duration').inputValue(),'8.');
  await page.locator('[data-path="/exercises/0/duration"] [data-blocking=true]').first().waitFor();
  await control('exercises/0/duration').fill('8');
  await valid(true);
  await button('Remove Exercises item at position 2').click();
  await expect('exercises/length',1);
  assert.equal(await button('Remove Exercises item at position 1').count(),0);
  check('List insertion, nested error and repair, stable reordering with invalid text, removal, minItems');

  assert(await control('color').isHidden());
  await page.locator('summary').press('Enter');
  await control('color').waitFor();
  await control('color').evaluate(node => {
    node.value = '#ff8800';
    node.dispatchEvent(new Event('input',{bubbles:true}));
  });
  await expect('color','#ff8800');
  check('Advanced disclosure and custom field');

  await role('combobox','Preset').selectOption({label:'Slow warm-up'});
  await expect('count_in/beats',4);
  assert.equal(await control('sound').locator(':checked').textContent(),'Chime');
  assert.equal(Number(await tempo.inputValue()),64);
  assert(await button('Remove Count in').isVisible());
  await tempo.fill('-');
  await valid(false);
  await button('Load example').click();
  await expect('tempo',112.5);
  await valid(true);
  assert.equal(await tempo.inputValue(),'112.5');
  assert.equal(await control('title').inputValue(),'Evening practice');
  assert(await enable.isVisible());
  await button('Reset').click();
  await expect('tempo',96);
  assert.deepEqual(await read(),initial);
  assert.equal(await control('sound').locator(':checked').textContent(),'Click');
  check('Preset, external replacement of invalid draft and reset');

  await page.setViewportSize({width:320,height:680});
  report.mobile = await noOverflow();
  await page.screenshot({path:`${dir}/mobile.png`, fullPage:true});
  assert.deepEqual(errors,[]);
  check('320px width and console');
  report.pass = true;
  console.log('forms PASS',report);
} catch (error) {
  report.failure = String(error);
  console.error(errors,await page.locator('body').innerText());
  await page.screenshot({path:`${dir}/failure.png`,fullPage:true});
  throw error;
} finally {
  await writeFile(`${dir}/forms.json`,JSON.stringify(report,null,2)+'\n');
  await browser.close();
  server.close();
}
