import assert from 'node:assert/strict';

// Inspect the saved part with its new session. All changes here are undone.
export async function inspectHistory({page:p,task,doc,ready,shot}) {
  const {history,root}=doc.parameters;
  const byKind=kind=>history.find(f=>f.op[kind])?.id;
  const first=byKind('sketch'), output=root.id, plate=task==='plate';
  const driver=doc.parameters.parameters.find(p=>p.symbol===(plate?'width':'radius')).id;
  const row=id=>p.click('#row-'+id);
  const engine=()=>p.locator('main').evaluate(el=>JSON.parse(el.dataset.engine));
  const open=async()=>{
    const section=p.locator('#feature-impact');
    if (!await section.evaluate(el=>el.open)) await section.locator('summary').click();
    assert.match(await section.innerText(),/Only Subtract can be suppressed/);
  };
  const jump=async(id,group)=>{
    await p.locator(`[data-links="${group}"] [data-related-id="${id}"]`).press('Enter');
    await p.locator(`#row-${id}[aria-pressed=true]`).waitFor();
  };
  await row(first);
  await open();
  await shot(task+'-dependencies');
  await jump(driver,'inputs');
  await p.locator('#feature-impact summary').click();
  const uses=await p.locator('[data-links="affected"] button').evaluateAll(nodes=>nodes.map(el=>el.dataset.relatedId));
  assert.deepEqual(uses.sort(),[...history.map(f=>f.id),...doc.parameters.parameters.filter(p=>p.symbol==='x').map(p=>p.id)].sort());
  await jump(first,'affected');
  await p.click('#edit-sketch');
  const impact=await p.innerText('#draw-impact');
  assert(impact.includes(`(${output})`));
  await p.click('#draw-cancel');
  assert.deepEqual((await ready()).configuration,doc);
  await row(output);
  await open();
  if (!plate) {
    assert.equal(await p.locator('#rollback-output').count(),0);
    await jump(first,'inputs');
    await row(output);
    const old=await engine();
    await p.fill('#dim-angle','0deg');
    await p.click('#part-apply');
    await p.locator('#part-error').filter({hasText:/revolve\.angle/}).waitFor();
    assert.equal((await engine()).accepted,old.accepted);
    assert(await p.isDisabled('#export'));
    await p.click('#part-cancel');
    assert.deepEqual((await ready()).configuration,doc);
    return;
  }
  const fillet=byKind('fillet'), pocket=byKind('pocket');
  const selected=history.find(f=>f.id===fillet).op.fillet.selection.id;
  await jump(fillet,'inputs');
  await open();
  await jump(selected,'inputs');
  const help=await p.innerText('#selection-repair');
  assert(help.includes(`(${output})`) && help.indexOf(`(${output})`)<help.indexOf(`(${fillet})`));
  await row(output);
  async function travel(control,id) {
    const before=(await engine()).revision;
    await p.click('#'+control);
    const m=await ready(before);
    assert.deepEqual(m.configuration,{...doc,parameters:{...doc.parameters,root:{...root,id}}});
    const feedback=await p.innerText('#regeneration-status');
    assert(feedback.startsWith('Output:') && feedback.includes(`(${id}) · Model revision`),feedback);
  }
  for (const id of [fillet,pocket,byKind('extrude')]) {
    await travel('rollback-output',id);
    await row(id);
    assert.match(await p.innerText('#row-'+output),/Inactive/);
  }
  await shot('plate-rolled-back');
  for (const id of [pocket,fillet,output]) await travel('part-undo',id);
  assert.deepEqual((await ready()).configuration,doc);
}
