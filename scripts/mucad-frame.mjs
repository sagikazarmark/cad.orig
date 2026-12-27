import assert from 'node:assert/strict';

// Wait for the accepted viewport revision, including when switching between
// models that both start at revision 1.
export async function displayedMesh(page,model,after=0){
  const ready=await page.waitForFunction(({model,after})=>{
    const root=document.querySelector('main')?.dataset;
    const view=JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    return document.querySelector(`[data-model="${model}"]`) && root?.current==='true' &&
      view?.revision===Number(root.revision) && view.revision>after &&
      {revision:view.revision,points:JSON.parse(root.positions)};
  },{model,after});
  try {return await ready.jsonValue();}
  finally {await ready.dispose();}
}

// Recovery replaces the form only. The accepted frame stays mounted even
// when the compiler that produced it is no longer available.
export async function restore(page){
  const action=page.getByRole('button',{name:'Restore last valid',exact:true});
  await action.waitFor();
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    const frame=JSON.parse(document.querySelector('section[data-frame]').dataset.frame);
    return {edit:Number(root.edit),current:root.current,revision:frame.revision,
      positions:root.positions,volume:document.querySelector('#volume').textContent,
      jobs:window.jobs?.length};
  });
  const before=await snapshot();
  assert.equal(before.current,'false');
  await action.click();
  await page.locator('main[data-current="true"]').waitFor();
  const after=await snapshot();
  assert.equal(after.edit,before.edit+1);
  assert.equal(after.revision,before.revision);
  assert.equal(after.positions,before.positions);
  assert.equal(after.volume,before.volume);
  assert.equal(after.jobs,before.jobs);
  assert.equal(await page.locator('#stale-preview,[data-finding],#config-message').count(),0);
  assert.equal(await action.count(),0);
  return {edit:after.edit,revision:after.revision,volume:after.volume};
}
