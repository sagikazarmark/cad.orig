import assert from 'node:assert/strict';
import {comparison,plateComparison} from './mucad-compare.mjs';
import {availability,step} from './mucad-history.mjs';
import {displayedMesh} from './mucad-frame.mjs';

const panel=page=>page.getByRole('region',{name:'Variations'});
const row=(page,name)=>panel(page).getByRole('group',{name,exact:true});
const action=(page,name,label)=>row(page,name).getByRole('button',{name:label,exact:true});
const input=page=>panel(page).getByRole('textbox',{name:'Variation name'});
const save=page=>panel(page).getByRole('button',{name:'Save',exact:true});
const state=page=>page.evaluate(()=>{
  const {edit,revision}=document.querySelector('main').dataset;
  return {edit:Number(edit),revision:Number(revision),jobs:window.jobs?.length};
});

export async function saveVariation(page,name){
  const before=await state(page);
  await input(page).fill(name);
  assert(await save(page).isEnabled());
  await input(page).press('Enter');
  await row(page,name.trim()).getByText('Current',{exact:true}).waitFor();
  assert.equal(await input(page).inputValue(),'');
  assert(await action(page,name.trim(),'Apply').isDisabled());
  assert.deepEqual(await state(page),before);
  return before.revision;
}

export async function applyVariation(page,name,revision){
  const before=await state(page);
  await action(page,name,'Apply').click();
  await page.waitForFunction(revision=>{
    const root=document.querySelector('main').dataset;
    const frame=JSON.parse(document.querySelector('section[data-frame]').dataset.frame || 'null');
    return root.current==='true' && Number(root.revision)===revision && frame?.revision===revision;
  },revision);
  assert.deepEqual(await state(page),{...before,edit:before.edit+1,revision});
  assert(await action(page,name,'Apply').isDisabled());
  assert.equal(await page.locator('#stale-preview,[data-finding],#compare-message,#config-message').count(),0);
}

export async function pinVariation(page,name){
  const before=await state(page);
  await action(page,name,'Pin').click();
  await action(page,name,'Unpin').waitFor();
  assert.equal(await page.locator('#pinned-variation').textContent(),name);
  assert.deepEqual(await state(page),before);
}

export async function confirmVariation(page,trigger,accept,expected=/named variations/){
  const dialog=page.waitForEvent('dialog');
  const pending=trigger();
  const prompt=await dialog;
  assert.equal(prompt.type(),'confirm');
  assert.match(prompt.message(),expected);
  if(accept)await prompt.accept();else await prompt.dismiss();
  await pending;
}

export async function removeVariation(page,name,accept=true){
  const before=await state(page);
  await confirmVariation(page,()=>action(page,name,'Remove').click(),accept,/Remove/);
  await row(page,name).waitFor({state:accept?'detached':'visible'});
  assert.deepEqual(await state(page),before);
}

export async function emptyVariations(page){
  assert.equal(await panel(page).getByRole('group').count(),0);
  assert.equal(await input(page).inputValue(),'');
}

export async function pausedVariations(page,name){
  assert(await save(page).isDisabled());
  assert(await action(page,name,'Apply').isDisabled());
  assert(await action(page,name,'Pin').isDisabled());
}

export async function plateVariations(page,dir,[base,wide]){
  await input(page).fill('   ');
  assert(await save(page).isDisabled());
  await input(page).fill('  original  ');
  assert(await save(page).isDisabled());
  assert.match(await page.locator('#variation-hint').textContent(),/name is in use/);
  const second='Wide';
  assert.equal(await saveVariation(page,second),wide.revision);
  await pinVariation(page,'Original');
  await plateComparison(page);
  await action(page,'Original','Unpin').click();
  assert.equal(await page.locator('#pinned-variation,table').count(),0);
  await pinVariation(page,'Original');
  await page.screenshot({path:`${dir}/variations.png`});
  await input(page).fill('Next design');
  assert(await save(page).isDisabled());
  await applyVariation(page,'Original',base.revision);
  assert.deepEqual((await comparison(page)).changes,[]);
  assert.equal(await input(page).inputValue(),'Next design');
  await step(page,'Undo',wide.revision);
  await plateComparison(page);
  await removeVariation(page,'Original',false);
  await removeVariation(page,'Original');
  await availability(page,true,true);
  await step(page,'Redo',base.revision);
  await applyVariation(page,second,wide.revision);
  await plateComparison(page);
  assert.equal(await page.locator('#pinned-variation').textContent(),'Original');
  await removeVariation(page,second);
  await input(page).fill('');
  await emptyVariations(page);
  return {original:base.revision,wide:wide.revision};
}

export async function variationLimit(page,saved){
  // The 90 mm variation predates the 20 edits retained by historyLimit.
  await applyVariation(page,'Middle',saved);
  const width=page.locator('input[name="/width"]');
  assert.equal(await width.inputValue(),'90');
  assert.deepEqual((await comparison(page)).changes,[['Plate width','80 mm → 90 mm']]);
  let after=saved;
  for(let w=91;w<=96;w++){
    await width.fill(String(w));
    const {revision}=await displayedMesh(page,'mount',after);
    after=revision;
    if(w<96)await saveVariation(page,`Fit ${w}`);
  }
  await input(page).fill('Fit 96');
  assert(await save(page).isDisabled());
  assert.match(await page.locator('#variation-hint').textContent(),/Remove/);
  await removeVariation(page,'Fit 92');
  await save(page).click();
  await row(page,'Fit 96').getByText('Current').waitFor();
  assert.equal(await panel(page).getByRole('group').count(),6);
  return {limit:6,restoredWidth:90};
}
