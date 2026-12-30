// Browser regression checks for standalone designs and the narrow editor.
// Uses disposable browser storage and the locally built UI + worker.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {serve, session} from './browser05.mjs';

const server = await serve(process.env.DIST || 'dist');
const {page, browser, errors} = await session({noGpu:true});
const loc = selector => page.locator(selector);
const button = name => page.getByRole('button', {name, exact:true});
const ready = () => loc('#export:enabled').waitFor({state:'attached'});
async function download(control) {
  const [file] = await Promise.all([page.waitForEvent('download'),control.click()]);
  return JSON.parse(await readFile(await file.path(),'utf8'));
}
async function checkDownloads() {
  const design = await download(loc('#save'));
  assert.equal(await loc('#workspace-feedback').innerText(), `Download started: ${design.model}.json`);
  await loc('#format').selectOption('stl');
  await loc('.manufacture').getByText(/in your slicer/).waitFor();
  const [mesh] = await Promise.all([page.waitForEvent('download'),loc('#export').click()]);
  assert.match(mesh.suggestedFilename(), /\.stl$/);
  assert.equal(await loc('#workspace-feedback').innerText(), `Download started: ${mesh.suggestedFilename()}`);
  await loc('#format').selectOption('step');
  return design;
}
async function checkProjectFocus() {
  await loc('#projects').click();
  await loc('#close-projects').press('Escape');
  await loc('#projects:focus').waitFor();
  assert.equal(await loc('#library').count(),0);
  await loc('#projects').press('Enter');
  await loc('#library input[aria-label="Open in session"]').press('Tab');
  await loc('#library').waitFor({state:'detached'});
  assert(await page.evaluate(()=>document.activeElement.closest('.actions') !== null));
}
const open = async path => {
  await page.goto(server.root + path);
  await loc('#projects').waitFor({state:'attached'});
  assert.equal(page.url(),server.root + path);
};
const check = async name => {
  assert(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth), name);
  if (process.env.SHOTS) await page.screenshot({path:`${process.env.SHOTS}/${name}.png`});
};
const generator = async id => {
  await loc('#model').selectOption(id);
  await page.waitForFunction(id => document.querySelector('#model').value === id, id);
  await ready();
};
async function confirm(action, accept=false) {
  const prompt = page.waitForEvent('dialog').then(async dialog => {
    assert.equal(dialog.type(),'confirm');
    await (accept ? dialog.accept() : dialog.dismiss());
    return dialog.message();
  });
  const [message] = await Promise.all([prompt,action()]);
  return message;
}
async function contrast(selector,pseudo) {
  const ratio = await loc(selector).first().evaluate((el,pseudo)=>{
    const canvas = document.createElement('canvas').getContext('2d');
    function luminance(color) {
      canvas.fillStyle = color;
      canvas.fillRect(0,0,1,1);
      const [r,g,b] = canvas.getImageData(0,0,1,1).data;
      const linear = c => c/255 <= .04045 ? c/3294.6 : ((c/255+.055)/1.055)**2.4;
      return .2126*linear(r)+.7152*linear(g)+.0722*linear(b);
    }
    let bg = el;
    while(getComputedStyle(bg).backgroundColor==='rgba(0, 0, 0, 0)')bg=bg.parentElement;
    const a=luminance(getComputedStyle(bg).backgroundColor);
    const b=luminance(getComputedStyle(el,pseudo).color);
    return (Math.max(a,b)+.05)/(Math.min(a,b)+.05);
  },pseudo);
  assert(ratio>=4.5,`${selector}: ${ratio.toFixed(2)}:1`);
}
try {
  await open('/cad-studio/');
  await ready();
  assert.equal(await loc('#new-part').count(),0);
  const original = await checkDownloads();
  const [editor] = await Promise.all([page.waitForEvent('popup'),loc('#open-editor').click()]);
  await editor.locator('#export:enabled').waitFor();
  await editor.setInputFiles('#import', {
    name:'solid-part.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(original)),
  });
  await editor.locator('footer output').filter({hasText:'Ready · build 2'}).waitFor();
  // The example cube uses one shared size. Detach just its width.
  await editor.click('#detach-width');
  await editor.fill('#dim-width','25mm');
  await editor.click('#part-apply');
  await editor.locator('#export:enabled').waitFor();
  assert.equal(parseFloat(await editor.inputValue('#dim-width')),25);
  assert.equal(parseFloat(await editor.inputValue('#dim-depth')),10);
  assert.equal(await loc('#find-operation').count(),0);
  assert.deepEqual(await download(loc('#save')),original);
  await editor.close();
  await open('/customizer/?model=washer');
  await ready();
  assert(await loc('#create').isEnabled());
  assert.equal(await loc('#new-part').count(),0);
  const bore = page.getByLabel('Bore (mm)',{exact:true});
  await checkProjectFocus();
  await checkDownloads();
  assert.match(await loc('#target option:checked').innerText(),/Washer/);
  await bore.fill('11');
  await loc('#export:disabled').waitFor();
  const issue = loc('[data-finding-summary] button');
  assert.match(await issue.innerText(), /^Bore \(mm\): Wall: 0\.5 mm \(minimum 1 mm\)\.$/);
  const guidance=await loc('.inputs').innerText();
  assert.match(guidance,/10 mm or less.*at least 13 mm/);
  assert.equal(guidance.split('Use a bore of').length,2);
  await issue.click();
  await loc('[name="/bore"]:focus').waitFor();
  await check('washer-repair');
  await bore.fill('6.6');
  await bore.press('Tab');
  await ready();
  assert.equal(await loc('#workspace-feedback').count(),0);
  assert.equal(await loc('#save-status').innerText(),'Session only');
  await button('Reset dimensions').click();
  await button('Undo reset').click();
  assert.equal(await bore.inputValue(),'6.6');
  await generator('enclosure');
  await check('enclosure');
  const firstPart = loc('.part [data-part]').first();
  const visibility = loc('.part input[type="checkbox"]').first();
  await firstPart.click();
  assert.equal(await firstPart.getAttribute('aria-pressed'),'true');
  await visibility.uncheck();
  assert(await firstPart.isDisabled());
  assert.equal(await firstPart.getAttribute('aria-pressed'),'false');
  await visibility.check();
  assert(await firstPart.isEnabled());
  const width = loc('[data-path="/width"] input').first();
  await width.fill('-1');
  await loc('[data-path="/width"] [aria-invalid=true]').first().waitFor();
  await loc('#export:disabled').waitFor();
  assert.equal(await loc('#restart').count(),0);
  assert.equal(await loc('[aria-label="Finding summary"] button').count(),1);
  await check('validation');
  await width.fill('105');
  await width.press('Tab');
  await ready();
  await width.fill('-1');
  await confirm(()=>loc('#model').selectOption('washer'));
  assert.equal(await loc('#model').inputValue(),'enclosure');
  assert.equal(await width.inputValue(),'-1');
  await confirm(()=>loc('#model').selectOption('washer'),true);
  await ready();
  await generator('enclosure');
  assert.equal(Number(await width.inputValue()),105);
  await generator('washer');
  assert.equal(await bore.inputValue(),'6.6');
  await loc('#import').setInputFiles('examples/mount.json');
  await loc('#model').evaluate(el=>el.blur());
  await page.waitForFunction(()=>document.querySelector('#model').value==='assembly');
  await ready();
  assert.equal(await page.evaluate(()=>document.documentElement.scrollHeight),800);
  await loc('input[name="name"]').fill('Edited mount');
  await button('Apply').click();
  await ready();
  await confirm(()=>loc('#import').setInputFiles('examples/reference.json'));
  assert.equal(await loc('input[name="name"]').inputValue(),'Edited mount');
  assert.equal(await loc('#source-save').count(),0);
  await generator('washer');
  await confirm(()=>loc('#import').setInputFiles('examples/reference.json'));
  assert.equal(await bore.inputValue(),'6.6');
  await loc('#projects').click();
  const mount = await download(button('Download Assembly (experimental) JSON'));
  assert.equal(mount.parameters.instances[0].name,'Edited mount');
  await loc('#close-projects').click();
  await generator('enclosure');
  assert.equal(Number(await width.inputValue()),105);
  await page.setViewportSize({width:390,height:844});
  await checkProjectFocus();
  assert(await loc('.brand svg').isVisible());
  assert(await loc('#model').isVisible());
  assert.equal(await loc('#save .compact-file-label').innerText(),'JSON');
  await check('phone-enclosure');
  const links = page.getByRole('navigation', {name:'Jump to panel'});
  for (const [name,id] of [['Inspect','assembly-heading'],['Export','export-heading'],['Design','parameters']]) {
    await links.getByRole('button',{name}).click();
    await loc(`#${id}:focus`).waitFor();
    const box = await loc(`#${id}`).boundingBox();
    const footer = await loc('footer').boundingBox();
    assert(box.y >= footer.y + footer.height && box.y+box.height <= 844, name);
    assert((await links.boundingBox()).y >= 0);
  }
  await page.keyboard.press('F6');
  await loc('#model-preview:focus').waitFor();
  assert(await loc('#model-preview').evaluate(el=>el.getBoundingClientRect().bottom<=innerHeight));
  await generator('gridfinity-layout');
  await page.getByText(/Plate full/).waitFor();
  await confirm(()=>loc('#grid-fork').click());
  assert.equal(await loc('#model').inputValue(),'gridfinity-layout');
  await button('Width +').click();
  await ready();
  await confirm(()=>loc('#grid-fork').click(),true);
  await loc('#return-rack').click();
  await ready();
  await loc('#cell-3-0').waitFor();
  await button('Width −').click();
  await ready();
  await loc('#prepare').click();
  await page.getByText(/5 copies awaiting placement/).waitFor();
  assert.equal(await loc('.placement-status .text-error').count(),0);
  assert(await loc('#export-plate').isDisabled());
  assert((await loc('.printer-summary').boundingBox()).y < (await loc('#bed').boundingBox()).y);
  await loc('.prep-nav').getByRole('button',{name:'Printer'}).click();
  await loc('#printer').waitFor();
  await loc('#printer').selectOption('Custom');
  const bedHeight = loc('#workspace').getByLabel('Height',{exact:true});
  await bedHeight.fill('10');
  await bedHeight.press('Tab');
  await loc('.placement-status').getByText(/Exceeds height/).first().waitFor();
  await contrast('.placement-status .text-error');
  assert(await loc('#export-plate').isDisabled());
  await loc('#printer').selectOption('Bambu Lab A1');
  await loc('#arrange').click();
  await loc('.prep-nav').getByRole('button',{name:'Export'}).click();
  await loc('#export-plate:enabled').waitFor();
  await contrast('.placement-status .text-success');
  await button('Show bed').click();
  await loc('#bed').scrollIntoViewIfNeeded();
  await loc('#bed [aria-label*="Bin a"]').first().waitFor();
  await button('Zoom to copy').click();
  assert.match(await loc('#bed').innerText(),/Bin a/);
  await button('Fit bed').click();
  await check('phone-prepare');
  // Leaving the changed plan and parked standalone designs must still warn.
  const [dialog] = await Promise.all([
    page.waitForEvent('dialog').then(async d => {await d.accept(); return d.type();}),
    open('/cad-studio/?parts&new'),
  ]);
  assert.equal(dialog,'beforeunload');
  await loc('.new-solid').waitFor();
  assert.equal(await loc('header strong').innerText(),'New solid part');
  assert.equal(await loc('#create').count(),0);
  await check('phone-new');
  assert.doesNotMatch(await loc('.inputs').innerText(), /replaces the solid/);
  await contrast('#find-operation','::placeholder');
  await button('Box').click();
  assert.doesNotMatch(await loc('.inspector').innerText(), /90deg|Counts/);
  await loc('#dim-width').fill('55');
  await page.locator('.stock-readings').getByText('55 mm',{exact:true}).waitFor();
  await check('phone-units');
  await loc('#part-apply').click();
  await ready();
  assert.equal(parseFloat(await loc('#dim-width').inputValue()),55);
  assert(await button('Delete').isDisabled());
  for (const name of ['Move up','Move down','Rewire and delete…']) assert.equal(await button(name).count(),0);
  for (const key of ['width','depth','height']) {
    const detach = page.getByRole('button',{name:`Local copy of ${key}`,exact:true});
    await detach.click();
    await page.waitForFunction(key=>{
      const el=document.querySelector(`#detach-${key}`), box=el.getBoundingClientRect();
      return el.getAttribute('aria-pressed')==='true' && document.elementFromPoint(box.x+box.width/2,box.y+box.height/2)===el;
    },key);
    assert.match(await loc('.draft-impact').innerText(),new RegExp(`own formula .*sharing ${key}`));
    await check(`phone-detach-${key}`);
    await loc('#part-cancel').click();
    await ready();
  }
  await loc('#dim-width').fill('65mm');
  assert.match(await loc('.draft-impact').innerText(),/Affects: Box/);
  await loc('.draft-impact').scrollIntoViewIfNeeded();
  const draftBox = await loc('.draft-impact').boundingBox();
  assert(draftBox.y + draftBox.height <= 844);
  await check('phone-draft');
  await loc('#part-apply').click();
  await ready();
  await check('phone-inspector');
  const previewHeight = async () => (await loc('article').boundingBox()).height;
  const height = await previewHeight();
  await loc('#show-history').click();
  assert.equal(await previewHeight(),height);
  await check('phone-history');
  await loc('#row-f1').click();
  await loc('#show-export').click();
  assert(await loc('#export').isVisible());
  assert(!await loc('.inputs').isVisible());
  await generator('washer');
  await page.getByText(/^Read-only preview\./).waitFor();
  assert.equal(await loc('#create, .parameter-form, #find-operation').count(),0);
  await check('phone-washer-preview');
  await generator('solid-part');
  await loc('#show-inspector').click();
  assert.equal(parseFloat(await loc('#dim-width').inputValue()),65);
  await page.setViewportSize({width:1280,height:800});
  await check('box');
  await loc('.jump-export').click();
  await loc('#export-heading:focus').waitFor();
  const exportBox = await loc('#export').boundingBox();
  assert(exportBox.y + exportBox.height <= 800);
  await loc('#row-f1').click();
  await loc('#properties:focus').waitFor();
  assert.equal(await loc('#part-output').evaluate(el=>el.scrollTop),0);
  await loc('#theme').click();
  await contrast('#find-operation','::placeholder');
  await check('box-dark');
  await loc('#all-operations').click();
  await button('Translate').click();
  await loc('#part-cancel').click();
  await loc('#fit').click();
  await page.keyboard.press('/');
  await loc('#find-operation:focus').waitFor();
  await page.keyboard.type('cyl');
  await loc('#projects').click();
  await loc('#close-projects').press('Escape');
  await loc('#projects:focus').waitFor();
  assert.equal(await loc('#find-operation').inputValue(),'cyl');
  await loc('#find-operation').focus();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await loc('#dim-diameter').waitFor();
  await page.keyboard.press('Escape');
  await confirm(()=>loc('#new-part').click());
  assert.equal(parseFloat(await loc('#dim-width').inputValue()),65);
  await generator('washer');
  await page.getByText(/^Read-only preview\./).waitFor();
  assert(await loc('#new-part').isEnabled());
  await loc('#projects').click();
  await button('New local project').click();
  await button('Save locally').click();
  await loc('#save-status:text-is("Saved locally")').waitFor();
  assert.match(await loc('#switch-document option:checked').innerText(),/Flat washer/);
  await loc('#projects').click();
  const backup = await download(loc('#backup'));
  assert.deepEqual(backup.documents.map(d=>d.design.model),['washer']);
  const solid = await download(button('Download Solid part JSON'));
  assert.equal(solid.parameters.parameters[0].expr.literal.value,65);
  assert.deepEqual(errors,[]);
  console.log('Standalone recovery, validation, Prepare, mobile panels and keyboard passed.');
} catch (error) {
  console.error(errors, (await loc('body').innerText()).slice(0,1250));
  if (process.env.SHOTS) await page.screenshot({path:`${process.env.SHOTS}/failure.png`});
  throw error;
} finally {
  await browser.close();
  server.close();
}
