import assert from 'node:assert/strict';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {comparison,pin,plateComparison,restorePin} from './mucad-compare.mjs';

const button=(page,name)=>page.getByRole('group',{name:'Preview history'})
  .getByRole('button',{name,exact:true});

export async function availability(page,undo,redo){
  assert.equal(await button(page,'Undo').isEnabled(),undo);
  assert.equal(await button(page,'Redo').isEnabled(),redo);
}

// Each traversal validates a fresh draft but displays the original checked
// packet. Wait for the viewport too: a previous revision can be lower.
export async function step(page,action,revision,shortcut){
  const before=await page.evaluate(()=>({
    edit:Number(document.querySelector('main').dataset.edit),jobs:window.jobs?.length,
  }));
  assert(await button(page,action).isEnabled());
  if(shortcut)await page.keyboard.press(shortcut);
  else await button(page,action).click();
  await page.waitForFunction(({edit,revision})=>{
    const root=document.querySelector('main').dataset;
    const frame=JSON.parse(document.querySelector('section[data-frame]').dataset.frame || 'null');
    return root.current==='true' && Number(root.edit)===edit+1 &&
      Number(root.revision)===revision && frame?.revision===revision;
  },{edit:before.edit,revision});
  assert.equal(await page.evaluate(()=>window.jobs?.length),before.jobs);
  assert.equal(await page.locator('#stale-preview,[data-finding],#config-message').count(),0);
}

export async function plateHistory(page,dir,[base,wide]){
  const width=page.locator('input[name="/width"]');
  await availability(page,true,false);
  // Leave native text undo and composing events alone.
  await width.focus();
  assert(await width.evaluate(el=>el.dispatchEvent(new KeyboardEvent('keydown',{
    key:'z',ctrlKey:true,bubbles:true,cancelable:true,
  }))));
  const orientation=page.locator('#orientation');
  await orientation.selectOption({label:'Top'});
  const canvas=await page.locator('canvas').elementHandle();
  await step(page,'Undo',base.revision);
  assert.equal(await width.inputValue(),'80');
  assert.deepEqual((await comparison(page)).changes,[]);
  await availability(page,false,true);
  assert.equal(await orientation.inputValue(),'Top');
  await page.screenshot({path:`${dir}/undo.png`});
  assert(await page.evaluate(()=>document.body.dispatchEvent(new KeyboardEvent('keydown',{
    key:'z',ctrlKey:true,shiftKey:true,isComposing:true,bubbles:true,cancelable:true,
  }))));
  await step(page,'Redo',wide.revision,'Control+Shift+z');
  assert.equal(await width.inputValue(),'100');
  await plateComparison(page);
  assert(await canvas.evaluate(el=>el===document.querySelector('canvas')));
  assert.equal(await orientation.inputValue(),'Top');
  await step(page,'Undo',base.revision,'Control+z');
  await step(page,'Redo',wide.revision,'Control+y');
  await step(page,'Undo',base.revision,'Meta+z');
  // Rejected edits and recovery cannot erase the redo branch.
  await width.fill('-');
  await page.locator('#stale-preview').waitFor();
  await availability(page,false,false);
  await restore(page);
  await availability(page,false,true);
  await step(page,'Redo',wide.revision,'Meta+Shift+z');
  assert.equal(await restorePin(page),base.revision);
  assert.equal(await width.inputValue(),'80');
  assert.equal(await orientation.inputValue(),'Top');
  assert(await canvas.evaluate(el=>el===document.querySelector('canvas')));
  await orientation.selectOption({label:'Isometric'});
  await orientation.blur();
  await availability(page,true,false);
  await step(page,'Undo',wide.revision);
  await plateComparison(page);
  await step(page,'Redo',base.revision);
  await step(page,'Undo',wide.revision);
  return {undo:base.revision,redo:wide.revision,orientation:'Top'};
}

export async function historyLimit(page){
  const width=page.locator('input[name="/width"]');
  const revisions=[];
  const start=Number(await page.locator('main').getAttribute('data-revision'));
  await pin(page);
  for(let w=81;w<=102;w++){
    await width.fill(String(w));
    const {revision}=await displayedMesh(page,'mount',revisions.at(-1) ?? start);
    revisions.push(revision);
  }
  for(let w=101;w>=82;w--){
    await step(page,'Undo',revisions[w-81]);
    assert.equal(await width.inputValue(),String(w));
  }
  await availability(page,false,true);
  // Returning from a rejected edit to the same number keeps redo.
  await width.fill('12');
  await page.locator('[data-path="/width"] [data-finding="microcad.clearance"]').waitFor();
  await availability(page,false,false);
  await width.fill('82.0');
  await displayedMesh(page,'mount',revisions.at(-1));
  await availability(page,false,true);
  // The pin survives eviction. Applying it branches from the current design.
  assert.equal(await restorePin(page),start);
  assert.equal(await width.inputValue(),'80');
  await availability(page,true,false);
  return {steps:20,oldest:82,newest:102,restoredPin:80};
}
