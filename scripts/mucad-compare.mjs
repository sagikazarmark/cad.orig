import assert from 'node:assert/strict';

const panel=page=>page.getByRole('region',{name:'Compare previews'});
const button=(page,name)=>panel(page).getByRole('button',{name,exact:true});
const counts=page=>page.evaluate(()=>[document.querySelector('main').dataset.edit,window.jobs?.length]);

export async function pin(page,replace=false){
  const before=await counts(page);
  await button(page,replace?'Update pin':'Pin for comparison').click();
  await panel(page).getByText('No parameter changes.').waitFor();
  assert.deepEqual(await counts(page),before);
}

export async function clearPin(page){
  const before=await counts(page);
  await button(page,'Clear pin').click();
  await button(page,'Pin for comparison').waitFor();
  assert.equal(await panel(page).locator('table').count(),0);
  assert.deepEqual(await counts(page),before);
}

export async function paused(page){
  await panel(page).getByText(/Comparison paused/).waitFor();
  assert(await button(page,'Update pin').isDisabled());
  assert.equal(await panel(page).locator('table,dl').count(),0);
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
