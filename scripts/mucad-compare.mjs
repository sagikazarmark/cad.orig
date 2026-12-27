import assert from 'node:assert/strict';
import {basename} from 'node:path';
import {noOverlay} from './mucad-overlay.mjs';

const panel=page=>page.getByRole('region',{name:'Compare previews'});
const button=(page,name)=>panel(page).getByRole('button',{name,exact:true});
const counts=page=>page.evaluate(()=>[Number(document.querySelector('main').dataset.edit),window.jobs?.length]);

export async function pin(page,replace=false){
  const before=await counts(page);
  await button(page,replace?'Update pin':'Pin for comparison').click();
  await panel(page).getByText('No parameter changes.').waitFor();
  assert(await button(page,'Restore pin').isDisabled());
  assert.deepEqual(await counts(page),before);
}

export async function restorePin(page){
  const [edit,jobs]=await counts(page);
  const previous=await page.locator('main').getAttribute('data-revision');
  const filename=await page.locator('#pinned-file').allTextContents();
  const action=button(page,'Restore pin');
  assert(await action.isEnabled());
  await action.click();
  // An old pin may predate the oldest history entry. A file pin has a
  // checked frame of its own, distinct from the original opening frame.
  await page.waitForFunction(({edit,previous})=>{
    const root=document.querySelector('main').dataset;
    const frame=JSON.parse(document.querySelector('section[data-frame]').dataset.frame || 'null');
    return root.current==='true' && Number(root.edit)===edit+1 && root.revision!==previous &&
      frame?.revision===Number(root.revision);
  },{edit,previous});
  assert.deepEqual(await counts(page),[edit+1,jobs]);
  assert(await action.isDisabled());
  assert.deepEqual(await page.locator('#pinned-file').allTextContents(),filename);
  assert.equal(await page.locator('#compare-message,#config-message,#stale-preview,[data-finding]').count(),0);
  const diff=await comparison(page);
  assert.deepEqual(diff.changes,[]);
  assert(diff.measures.every(row=>row[2]==='0.00'));
  return Number(await page.locator('main').getAttribute('data-revision'));
}

export async function clearPin(page){
  const before=await counts(page);
  await button(page,'Clear pin').click();
  await button(page,'Pin for comparison').waitFor();
  assert.equal(await panel(page).locator('table').count(),0);
  await noOverlay(page);
  assert.deepEqual(await counts(page),before);
}

export async function paused(page){
  await panel(page).getByText(/Comparison paused/).waitFor();
  assert(await button(page,'Update pin').isDisabled());
  assert(await button(page,'Restore pin').isDisabled());
  assert.equal(await panel(page).locator('table,dl').count(),0);
  assert(await panel(page).getByRole('checkbox',{name:'Overlay pinned edges'}).isDisabled());
  assert.equal(await page.getByText('X-ray context').count(),0);
}

export async function comparison(page){
  const area=panel(page);
  await area.getByRole('table').waitFor();
  const result=await area.evaluate(el=>({
    measures:[...el.querySelectorAll('tbody tr')].map(tr=>[...tr.cells].map(cell=>cell.textContent)),
    changes:[...el.querySelectorAll('dl div')].map(row=>[...row.children].map(cell=>cell.textContent)),
  }));
  assert.equal(result.measures.length,4);
  return result;
}

export async function plateComparison(page){
  const result=await comparison(page);
  assert.deepEqual(result.measures,[
    ['X (mm)','80.00','+20.00'],['Y (mm)','50.00','0.00'],
    ['Z (mm)','6.00','0.00'],['Volume (mm³)','23698.89','+6000.00'],
  ]);
  assert.deepEqual(result.changes,[['Plate width','80 mm → 100 mm']]);
  return result;
}

export async function compareFile(page,input,error){
  const editor=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return {edit:root.edit,revision:root.revision,positions:root.positions,
      volume:document.querySelector('#volume').textContent,
      history:[...document.querySelectorAll('[aria-label="Preview history"] button')].map(b=>b.disabled),
      fields:[...document.querySelectorAll('.parameter-form [name]')].map(f=>[f.name,f.value,f.checked])};
  });
  const before=await editor();
  const picker=await page.locator('#compare-config').elementHandle();
  await picker.setInputFiles(input);
  await page.waitForFunction(el=>!el.isConnected,picker);
  const status=page.locator('#compare-message');
  if(error){
    await status.filter({hasText:error}).waitFor();
  }else{
    await status.waitFor({state:'detached'});
    await page.locator('#pinned-file').waitFor();
    assert.equal(await page.locator('#pinned-file').textContent(),typeof input==='string'?basename(input):input.name);
  }
  assert.deepEqual(await editor(),before);
  assert(await page.getByRole('button',{name:'Download JSON'}).isEnabled());
}
