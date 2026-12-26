import assert from 'node:assert/strict';

// Two temporary branches on the reopened plate. Keep the saved part intact
// for Prepare and the assembly snapshot, including the original finish IDs.
export async function repair({page:p,task,doc,ready,shot}) {
  assert.equal(task,'plate');
  const {history,root}=doc.parameters;
  const feature=id=>history.find(f=>f.id===id);
  const chamfer=feature(root.id).op.chamfer;
  const fillet=feature(chamfer.target.id).op.fillet;
  const front=feature(fillet.selection.id), back=feature(chamfer.selection.id);
  const {target,reference}=front.op.selection;
  const [a,b,c]=reference.lineage.corners;
  assert.deepEqual([reference.member.edge,back.op.selection.reference.member.edge],[a,c]);
  assert.deepEqual(target,fillet.target);
  assert.deepEqual(target,back.op.selection.target);

  const row=id=>p.click('#row-'+id);
  const action=name=>p.locator('#part-output').getByRole('button',{name,exact:true});
  const apply=p.locator('#part-apply');
  const receipt=()=>p.locator('.inputs').evaluate(({dataset:d})=>({
    revision:+d.revision,undo:+d.undo,redo:+d.redo,command:JSON.parse(d.command||'null'),
  }));
  const volume=m=>m.parts[0].volume_mm3;
  const undo=[];
  let current=await ready();
  assert.deepEqual(current.configuration,doc);
  const original=volume(current);
  async function commit(control,edit) {
    const before=await receipt();
    await control.click();
    const next=await ready(current.revision);
    const after=await receipt();
    assert.equal(after.revision,before.revision+1);
    assert.equal(after.command.expected_revision,before.revision);
    if (edit==='undo') {
      assert.equal(after.command.action,'undo');
      const previous=undo.pop();
      assert.deepEqual(next.configuration,previous.configuration);
      assert(Math.abs(volume(next)-volume(previous))<.001);
    } else {
      if (edit) assert.deepEqual(after.command.action,{batch:{edits:[edit]}});
      undo.push(current);
    }
    assert.equal(after.undo,before.undo+(edit==='undo' ? -1 : 1));
    assert.equal(after.redo,edit==='undo' ? before.redo+1 : 0);
    current=next;
    return next.configuration;
  }
  async function rewind() {
    while (undo.length) await commit(p.locator('#part-undo'),'undo');
    assert.deepEqual(current.configuration,doc);
  }

  // Cut a second, independent Ø4 through-hole in the 6 mm finished plate.
  await row(root.id);
  assert.equal(await action('Suppress').count(),0);
  await p.getByRole('button',{name:'Subtract',exact:true}).click();
  assert.equal(await p.inputValue('#port-0'),root.id);
  await p.selectOption('#cutter','Cylinder');
  for (const [key,value] of Object.entries({diameter:4,height:8,x:20,y:25,z:-1}))
    await p.fill('#dim-'+key,value+'mm');
  assert(await p.isChecked('#publish'));
  const cut=await commit(apply);
  assert.equal(cut.parameters.history.length,history.length+3);
  assert.deepEqual(cut.parameters.parameters.slice(0,doc.parameters.parameters.length),doc.parameters.parameters);
  const [tool,placed,difference]=cut.parameters.history.slice(history.length);
  assert.deepEqual(cut.parameters.history.slice(0,history.length),history);
  assert(tool.op.cylinder && placed.op.translate.input.id===tool.id);
  assert.deepEqual(difference.op.difference,{target:root,cutters:[{id:placed.id,role:'solid'}]});
  const {id}=difference;
  assert.equal(cut.parameters.root.id,id);
  assert.equal(difference.suppressed,false);
  const drilled=original-24*Math.PI;
  assert(Math.abs(volume(current)-drilled)<.001);
  await row(front.id);
  const guide=await p.innerText('#selection-repair');
  assert(guide.includes(`(${id})`) && guide.includes('rewire'),guide);
  await row(id);
  const bypass=structuredClone(cut);
  bypass.parameters.history.at(-1).suppressed=true;
  assert.deepEqual(await commit(action('Suppress'),{suppress:{id,suppressed:true}}),bypass);
  assert(Math.abs(volume(current)-original)<.001);
  assert.match(await p.innerText('#row-'+id),/Suppressed/);
  await action('Restore').scrollIntoViewIfNeeded();
  await shot('plate-suppressed');
  assert.deepEqual(await commit(action('Restore'),{suppress:{id,suppressed:false}}),cut);
  assert(Math.abs(volume(current)-drilled)<.001);
  assert.doesNotMatch(await p.innerText('#row-'+id),/Suppressed/);
  await action('Suppress').scrollIntoViewIfNeeded();
  await shot('plate-restored');
  await rewind();

  // Merely changing the output leaves both finish bindings in force.
  await row(target.id);
  const expected=structuredClone(doc);
  expected.parameters.root=target;
  assert.deepEqual(await commit(action('Set output'),{root:{source:target}}),expected);
  const help=p.locator('#selection-repair');
  async function pick(consumed) {
    await row(front.id);
    await p.locator(`#saved-selection[data-member="${a}"][data-target="${target.id}"]`).waitFor();
    assert.equal(await help.count(),consumed ? 1 : 0);
    await p.click('#reselect');
    await p.locator('#pick-choice[data-member=""]').waitFor();
    assert(await apply.isDisabled());
    await p.click('#pick-edge-'+b);
    await p.locator(`#pick-choice[data-member="${b}"]`).waitFor();
    assert.equal(await p.getAttribute('#pick-edge-'+b,'aria-pressed'),'true');
  }
  const before=await receipt();
  await pick(true);
  await apply.click();
  await p.locator('#part-error').filter({hasText:/finish\.reference/}).waitFor();
  assert.deepEqual(await receipt(),before);
  assert(await p.isDisabled('#export') && await p.isDisabled('#prepare'));
  await shot('plate-repair-blocked');
  await p.click('#part-cancel');
  assert.deepEqual(await ready(),current);

  const order=[root.id,chamfer.target.id];
  assert.deepEqual((await help.innerText()).match(/\([^)]+\)/g),order.map(key=>`(${key})`));
  await help.scrollIntoViewIfNeeded();
  await shot('plate-repair-order');
  for (const key of order) {
    await row(key);
    assert.equal(expected.parameters.history.pop().id,key);
    assert.deepEqual(await commit(action('Delete'),{delete:{id:key}}),expected);
  }
  await pick(false);
  // Only the chosen member may change. Check the entire document, including
  // the other saved selection and the now-unused finish dimensions.
  const selection=expected.parameters.history.find(f=>f.id===front.id).op.selection;
  selection.reference.member.edge=b;
  const source=current.selection_source;
  assert.match(source,/^[a-f0-9]{64}$/);
  assert.deepEqual(await commit(apply,{reselect:{id:front.id,source,...selection}}),expected);
  await p.locator(`#saved-selection[data-member="${b}"][data-target="${target.id}"]`).waitFor();
  assert.equal(await p.locator('#finish-from-'+front.id).count(),0);
  await p.locator(`#finish-from-${back.id}:enabled`).waitFor();
  await shot('plate-repaired');
  await row(back.id);
  await p.locator(`#saved-selection[data-member="${c}"][data-target="${target.id}"]`).waitFor();
  await rewind();
}
