import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

export function frameSizing(page,goal='opening'){
  const form=page.getByRole('form',{name:`Size by ${goal}`});
  return {
    select:page.getByRole('combobox',{name:'Size by',exact:true}),
    target:form.getByRole('textbox',{name:`Minimum ${goal} width (mm)`}),
    widthMode:form.getByRole('radio',{name:'Width'}),
    rimMode:form.getByRole('radio',{name:'Rim'}),
    ledgeMode:form.getByRole('radio',{name:'Ledge'}),
    apply:form.getByRole('button',{name:/^Set (width|rim|ledge)$/}),
    hint:form.getByRole('status'),
  };
}

export function frameFit(page){
  const form=page.getByRole('form',{name:'Size by inside dimensions'});
  return {
    select:page.getByRole('combobox',{name:'Size by',exact:true}),
    recess:form.getByRole('textbox',{name:'Recess',exact:true}),
    opening:form.getByRole('textbox',{name:'Opening',exact:true}),
    apply:form.getByRole('button',{name:'Set rim and ledge'}),
    hint:form.getByRole('status'),
  };
}

// Independently measure the bottom, ledge and top loops. A bounding box
// alone cannot distinguish either change to the inside of this frame.
export async function frame(page,{outer,rim,ledge},after){
  const {revision,points}=await displayedMesh(page,'frame',after);
  const recess=outer-2*rim,opening=outer-2*(rim+ledge);
  assert(opening>=4);
  assert.deepEqual(new Set(points.map(p=>p[2])),new Set([0,3,8]));
  for(const [z,widths] of [[0,[outer,opening]],[3,[opening,recess]],[8,[outer,recess]]]){
    const corners=points.filter(p=>p[2]===z).map(([x,y])=>`${x},${y}`);
    const expected=widths.flatMap(d=>[-d/2,d/2].flatMap(x=>[`${x},${-d/2}`,`${x},${d/2}`]));
    assert.deepEqual(new Set(corners),new Set(expected));
  }
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-(8*outer**2-5*recess**2-3*opening**2))<0.01);
  for(const [label,value] of [['Recess width',recess],['Opening width',opening]])
    assert.equal(await page.getByRole('status',{name:label}).textContent(),`${value} mm`);
  assert.deepEqual(await page.locator('#derived-dimensions p').allTextContents(),
    ['Outside width − 2 × Rim width','Recess width − 2 × Ledge width']);
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,outer,rim,ledge,recess,opening,volume};
}

function snapshot(page){
  return page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
}

async function checkOpening(page,original){
  const {target,widthMode,rimMode,ledgeMode,apply,hint,select}=frameSizing(page);
  const before=await snapshot(page);
  assert.equal(await select.inputValue(),'opening');
  assert(await widthMode.isChecked());
  assert.equal(await target.inputValue(),'');
  assert(await apply.isDisabled());
  for(const text of ['-','4e1','3.999','4.0001','100.001']){
    await target.fill(text);
    assert.equal(await target.getAttribute('aria-invalid'),'true');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/4 to 100 mm for this rim and ledge/);
  await target.fill('50');
  await widthMode.press('ArrowRight');
  assert(await rimMode.isChecked());
  assert.equal(await hint.textContent(),'Rim width: 1 mm · 50 mm opening');
  await rimMode.press('ArrowRight');
  assert(await ledgeMode.isChecked());
  assert.match(await hint.textContent(),/4 to 46 mm for this outside width and rim/);
  assert(await apply.isDisabled());
  for(const [mode,label,limit,min,max,odd] of [
    [widthMode,'Outside width',100,'24 mm · 4','120 mm · 100','64.125 mm · 44.125'],
    [rimMode,'Rim width',50,'16 mm · 20','1 mm · 50','3.937 mm · 44.126'],
    [ledgeMode,'Ledge width',46,'12 mm · 24','1 mm · 46','1.937 mm · 44.126'],
  ]){
    await mode.check();
    for(const [text,expected] of [['4',min],[String(limit),max],['44.125',odd]]){
      await target.fill(text);
      assert.equal(await hint.textContent(),`${label}: ${expected} mm opening`);
      assert(await apply.isEnabled());
    }
    await target.fill(`${limit}.001`);
    assert(await apply.isDisabled());
    await target.fill('40');
    assert.match(await hint.textContent(),/Already set/);
    assert(await apply.isDisabled());
  }
  assert.deepEqual(await snapshot(page),before);
  // Keep the same target and start each alternative from the original pin.
  await target.fill('44');
  const results=[];
  for(const [mode,edit,recess,delta] of [
    [widthMode,{outer:64},52,'+960.00'],
    [rimMode,{rim:4},52,'-3008.00'],
    [ledgeMode,{ledge:2},48,'-1008.00'],
  ]){
    await mode.check();
    if(mode===widthMode)await target.press('Enter');
    else await apply.click();
    const result=await frame(page,{...original,...edit},results.at(-1)?.revision??original.revision);
    results.push(result);
    assert.equal(result.opening,44);
    assert.equal(result.recess,recess);
    assert(await apply.isDisabled());
    const diff=await comparison(page);
    assert.deepEqual(diff.changes.at(-1),['Opening width','40 mm → 44 mm']);
    assert.equal(diff.changes.some(([name])=>name==='Recess width'),mode!==ledgeMode);
    assert.equal(diff.measures.at(-1)[2],delta);
    await step(page,'Undo',original.revision);
    await frame(page,original);
    assert(await mode.isChecked());
    assert.equal(await target.inputValue(),'44');
    assert(await apply.isEnabled());
  }
  await step(page,'Redo',results.at(-1).revision);
  await frame(page,results.at(-1));
  await restorePin(page);
  await frame(page,original);
  return results;
}

async function checkRecess(page,original){
  const opening=frameSizing(page);
  const {target,widthMode,rimMode,ledgeMode,apply,hint,select}=frameSizing(page,'recess');
  const before=await snapshot(page);
  await select.selectOption({label:'Recess width'});
  assert.equal(await target.inputValue(),'');
  assert(await widthMode.isChecked());
  assert.equal(await ledgeMode.count(),0);
  assert(await apply.isDisabled());
  for(const text of ['-','5.999','6.0001','108.001']){
    await target.fill(text);
    assert.equal(await target.getAttribute('aria-invalid'),'true');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/6 to 108 mm/);
  for(const [text,expected] of [
    ['6','24 mm · 12 mm recess · 4 mm opening. The opening needs at least 4 mm.'],
    ['12','24 mm · 12 mm recess · 4 mm opening'],
    ['12.001','24.001 mm · 12.001 mm recess · 4.001 mm opening'],
    ['108','120 mm · 108 mm recess · 100 mm opening'],
  ]){
    await target.fill(text);
    assert.equal(await hint.textContent(),`Outside width: ${expected}`);
    assert(await apply.isEnabled());
  }
  await widthMode.press('ArrowRight');
  assert(await rimMode.isChecked());
  assert.match(await hint.textContent(),/6 to 58 mm/);
  assert(await apply.isDisabled());
  await target.fill('6');
  assert.equal(await hint.textContent(),'Rim width: 16 mm · 28 mm recess · 20 mm opening');
  await target.fill('50.251');
  assert.equal(await hint.textContent(),'Rim width: 4.874 mm · 50.252 mm recess · 42.252 mm opening');
  await select.selectOption('opening');
  assert.equal(await opening.target.inputValue(),'44');
  assert(await opening.ledgeMode.isChecked());
  await select.selectOption('recess');
  assert.equal(await target.inputValue(),'50.251');
  assert(await rimMode.isChecked());
  assert.deepEqual(await snapshot(page),before);

  await target.fill('50.25');
  await target.press('Enter');
  const narrow=await frame(page,{...original,rim:4.875},original.revision);
  assert(await apply.isDisabled());
  assert.deepEqual((await comparison(page)).changes,[
    ['Rim width','6 mm → 4.875 mm'],['Recess width','48 mm → 50.25 mm'],
    ['Opening width','40 mm → 42.25 mm'],
  ]);
  await step(page,'Undo',original.revision);
  await widthMode.check();
  await apply.click();
  const wide=await frame(page,{...original,outer:62.25},narrow.revision);
  assert.equal(wide.recess,narrow.recess);
  assert.equal(wide.opening,narrow.opening);
  await target.fill('6');
  await apply.click();
  const limited=await frame(page,{...original,outer:24},wide.revision);
  assert.equal(limited.opening,4);
  assert.equal(limited.recess,12);
  await step(page,'Undo',wide.revision);
  assert.equal(await target.inputValue(),'6');
  await step(page,'Redo',limited.revision);
  assert(await apply.isDisabled());
  await restorePin(page);
  await select.selectOption('opening');
  assert(await opening.ledgeMode.isChecked());
  return [narrow,wide,limited];
}

async function checkFit(page,original){
  const {select,recess,opening,apply,hint}=frameFit(page);
  const before=await snapshot(page);
  await select.selectOption({label:'Recess and opening'});
  assert.equal(await recess.inputValue(),'');
  assert.equal(await opening.inputValue(),'');
  assert(await apply.isDisabled());
  for(const text of ['-','5.999','52.0001','58.001']){
    await recess.fill(text);
    assert.equal(await recess.getAttribute('aria-invalid'),'true');
    assert.equal(await opening.getAttribute('aria-invalid'),'false');
    assert.match(await hint.textContent(),/recess width from 6 to 58 mm/);
    assert(await apply.isDisabled());
  }
  await recess.fill('52');
  assert(await apply.isDisabled());
  for(const text of ['3.999','4e1','56.001']){
    await opening.fill(text);
    assert.equal(await opening.getAttribute('aria-invalid'),'true');
    assert.equal(await recess.getAttribute('aria-invalid'),'false');
    assert.match(await hint.textContent(),/opening width from 4 to 56 mm/);
    assert(await apply.isDisabled());
  }
  // Both are minimums. A large opening needs a ledge on either side;
  // a wide recess can leave a larger opening even at the ledge limit.
  for(const [r,o,rim,ledge,pocket,hole] of [
    [6,4,16,12,28,4],[58,56,1,1,58,56],[48,48,5,1,50,48],
    [58,4,1,12,58,34],[50.251,44.001,4.874,3.125,50.252,44.002],
    [50.001,44,4.999,3.001,50.002,44],
  ]){
    await recess.fill(String(r));
    await opening.fill(String(o));
    assert.equal(await hint.textContent(),`Rim: ${rim} mm · Ledge: ${ledge} mm\nRecess: ${pocket} mm · Opening: ${hole} mm`);
    assert(await apply.isEnabled());
  }
  await recess.fill('48');
  await opening.fill('40');
  assert.match(await hint.textContent(),/Already set/);
  assert(await apply.isDisabled());
  await recess.fill('52');
  await opening.fill('46');
  await select.selectOption('recess');
  assert.equal(await frameSizing(page,'recess').target.inputValue(),'6');
  await select.selectOption('opening');
  assert.equal(await frameSizing(page).target.inputValue(),'44');
  assert(await frameSizing(page).ledgeMode.isChecked());
  await select.selectOption('both');
  assert.equal(await recess.inputValue(),'52');
  assert.equal(await opening.inputValue(),'46');
  assert.deepEqual(await snapshot(page),before);
  await opening.press('Enter');
  const fitted=await frame(page,{...original,rim:4,ledge:3},original.revision);
  assert(await apply.isDisabled());
  assert.deepEqual((await comparison(page)).changes,[
    ['Rim width','6 mm → 4 mm'],['Ledge width','4 mm → 3 mm'],
    ['Recess width','48 mm → 52 mm'],['Opening width','40 mm → 46 mm'],
  ]);
  await step(page,'Undo',original.revision);
  await frame(page,original);
  assert(await apply.isEnabled());
  await step(page,'Redo',fitted.revision);
  await frame(page,fitted);
  await recess.fill('6');
  await opening.fill('4');
  await apply.click();
  const limited=await frame(page,{...original,rim:16,ledge:12},fitted.revision);
  assert.equal(limited.opening,4);
  await restorePin(page);
  await frame(page,original);
  assert.equal(await hint.textContent(),'Rim: 16 mm · Ledge: 12 mm\nRecess: 28 mm · Opening: 4 mm');
  await select.selectOption('opening');
  return [fitted,limited];
}

export async function checkFrame(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await frame(page,values,samples.at(-1)?.revision));
  const defaults={outer:60,rim:6,ledge:4};
  const wide={...defaults,rim:8};
  const edited={...wide,ledge:5.125};
  const outside=page.locator('input[name="/outer"]');
  const rim=page.locator('input[name="/rim"]');
  const ledge=page.locator('input[name="/ledge"]');
  const outputs=page.locator('#derived-dimensions output');
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Recessed frame'});
  await sample(defaults);
  await pin(page);
  const sized=await checkOpening(page,samples[0]);
  sized.push(...await checkRecess(page,samples[0]));
  sized.push(...await checkFit(page,samples[0]));
  const {target,apply,widthMode,rimMode,ledgeMode,hint}=frameSizing(page);
  await rim.fill('8');
  await sample(wide);
  assert.deepEqual((await comparison(page)).changes,[
    ['Rim width','6 mm → 8 mm'],['Recess width','48 mm → 44 mm'],['Opening width','40 mm → 36 mm'],
  ]);
  await overlay(page,true);
  await page.screenshot({path:`${dir}/frame.png`});
  await pin(page,true);
  await ledge.fill('5.125');
  await sample(edited);
  assert.deepEqual((await comparison(page)).changes,[
    ['Ledge width','4 mm → 5.125 mm'],['Opening width','36 mm → 33.75 mm'],
  ]);
  await downloadConfig(page,dir,'frame',edited);
  await step(page,'Undo',samples[1].revision);
  await frame(page,wide);
  await step(page,'Redo',samples[2].revision);
  await frame(page,edited);
  await outside.fill('30.25');
  await sample({...edited,outer:30.25});
  await target.fill('4');
  assert.match(await hint.textContent(),/Already set/);
  await outside.fill('-');
  await page.locator('#stale-preview').waitFor();
  assert(await frameSizing(page).select.isDisabled());
  assert(await target.isDisabled());
  assert(await apply.isDisabled());
  assert.deepEqual(await outputs.allTextContents(),['—','—']);
  await outside.fill('30');
  await page.locator('[data-path="/ledge"] [data-finding="microcad.clearance"]').waitFor();
  assert(await ledgeMode.isDisabled());
  assert.deepEqual(await outputs.allTextContents(),['—','—']);
  await restore(page);
  await frame(page,{...edited,outer:30.25});
  assert(await target.isEnabled());
  await compareFile(page,`${dir}/frame.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','60 mm → 30.25 mm'],['Recess width','44 mm → 14.25 mm'],['Opening width','33.75 mm → 4 mm'],
  ]);
  await restorePin(page);
  await frame(page,edited);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Wide ledge'});
  await sample({outer:80,rim:8,ledge:10});
  // Rounded intermediate display (68 mm) would incorrectly give 60 mm.
  await rim.fill('6.0000002');
  const {revision}=await displayedMesh(page,'frame',samples.at(-1).revision);
  await ledge.fill('4.0000002');
  const fine=await displayedMesh(page,'frame',revision);
  assert.deepEqual(await outputs.allTextContents(),['68 mm','59.999999 mm']);
  await target.fill('60');
  // Either fixed offset can be finer than the search grid. Rounding
  // the recess to 68 first would give an undersized through-opening.
  assert.equal(await hint.textContent(),'Ledge width: 3.999 mm · 60.002 mm opening');
  await rimMode.check();
  assert.equal(await hint.textContent(),'Rim width: 5.999 mm · 60.002 mm opening');
  await widthMode.check();
  assert.equal(await hint.textContent(),'Outside width: 80.001 mm · 60.000999 mm opening');
  await target.fill('100');
  assert.match(await hint.textContent(),/4 to 99.999 mm/);
  const pocket=frameSizing(page,'recess');
  await pocket.select.selectOption('recess');
  await pocket.target.fill('68');
  assert.equal(await pocket.hint.textContent(),'Outside width: 80.001 mm · 68.001 mm recess · 60.000999 mm opening');
  await pocket.target.fill('11');
  assert.equal(await pocket.hint.textContent(),
    'Outside width: 24.001 mm · 12.001 mm recess · 4.000999 mm opening. The opening needs at least 4 mm.');
  // Now only the ledge is off-grid. A 24 mm frame would give a 12 mm
  // recess but only a 3.9999996 mm opening, which displays as 4 mm.
  await rim.fill('6');
  const reset=await displayedMesh(page,'frame',fine.revision);
  assert.equal(await pocket.hint.textContent(),
    'Outside width: 24.001 mm · 12.001 mm recess · 4.001 mm opening. The opening needs at least 4 mm.');
  // The outside width displays as 60 mm, but a 4 mm rim would undershoot
  // both targets. Preserve the finer value when submitting the edit.
  await outside.fill('59.9999998');
  const precise=await displayedMesh(page,'frame',reset.revision);
  const fit=frameFit(page);
  await fit.select.selectOption('both');
  await fit.recess.fill('58');
  assert.match(await fit.hint.textContent(),/6 to 57.999 mm/);
  await fit.recess.fill('52');
  await fit.opening.fill('46');
  assert.equal(await fit.hint.textContent(),'Rim: 3.999 mm · Ledge: 3 mm\nRecess: 52.002 mm · Opening: 46.002 mm');
  await fit.apply.click();
  await displayedMesh(page,'frame',precise.revision);
  assert.deepEqual(await outputs.allTextContents(),['52.002 mm','46.002 mm']);
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='frame'));
  assert.equal(jobs.length,20);
  assert.deepEqual(jobs.slice(1,4).map(j=>[j.outer,j.rim,j.ledge]),[[64,6,4],[60,4,4],[60,6,2]]);
  assert.deepEqual(jobs.slice(4,7).map(j=>[j.outer,j.rim,j.ledge]),[[60,4.875,4],[62.25,6,4],[24,6,4]]);
  assert.deepEqual(jobs.slice(7,9).map(j=>[j.outer,j.rim,j.ledge]),[[60,4,3],[60,16,12]]);
  assert.deepEqual([jobs.at(-1).outer,jobs.at(-1).rim,jobs.at(-1).ledge],[59.9999998,3.999,3]);
  for(const job of jobs)assert.deepEqual(Object.keys(job).sort(),['id','ledge','outer','revision','rim']);
  return [samples[0],...sized,...samples.slice(1)];
}
