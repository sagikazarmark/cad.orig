import assert from 'node:assert/strict';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

// Measure the floor and rim independently of the formulas sent to the editor.
export async function cavity(page,model,{width,depth,height,wall},after){
  const {revision,points}=await displayedMesh(page,model,after);
  const corners=(w,d)=>[-w/2,w/2].flatMap(x=>[`${x},${-d/2}`,`${x},${d/2}`]);
  const at=z=>points.filter(p=>p[2]===z);
  const outline=z=>new Set(at(z).map(([x,y])=>`${x},${y}`));
  const levels=[...new Set(points.map(p=>p[2]))].sort((a,b)=>a-b);
  assert.deepEqual(levels,[0,wall,height]);
  const outer=corners(width,depth),inner=corners(width-2*wall,depth-2*wall);
  assert.deepEqual(outline(0),new Set(outer));
  assert.deepEqual(outline(wall),new Set(inner));
  assert.deepEqual(outline(height),new Set([...outer,...inner]));
  const span=i=>{
    const axis=at(wall).map(p=>p[i]);
    return Math.max(...axis)-Math.min(...axis);
  };
  const area=span(0)*span(1),insideHeight=levels[2]-levels[1],capacity=area*insideHeight;
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume+capacity-width*depth*height)<0.01);
  const output=name=>page.getByRole('status',{name,exact:true}).textContent();
  assert.equal(await output('Inside width'),`${span(0)} mm`);
  assert.equal(await output('Floor area'),`${area} mm²`);
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  return {revision,insideDepth:span(1),insideHeight,area,capacity,volume};
}

export async function tray(page,{width,depth,wall},after){
  const {revision,insideDepth,area,volume}=await cavity(page,'tray',{width,depth,wall,height:20},after);
  assert(area>=600);
  assert.equal(await page.getByRole('status',{name:'Inside depth',exact:true}).textContent(),`${insideDepth} mm`);
  assert.equal(await page.locator('#derived-dimensions p').last().textContent(),'Inside width × Inside depth');
  return {revision,width,depth,wall,area,volume};
}

export function traySizing(page){
  const form=page.getByRole('form',{name:'Size by floor area'});
  return {
    target:form.getByRole('textbox',{name:'Minimum floor area (mm²)'}),
    widthMode:form.getByRole('radio',{name:'Width'}),
    depthMode:form.getByRole('radio',{name:'Depth'}),
    wallMode:form.getByRole('radio',{name:'Wall',exact:true}),
    apply:form.getByRole('button',{name:/^Set (width|depth|thickness)$/}),
    hint:form.getByRole('status'),
  };
}

export function trayFit(page){
  const form=page.getByRole('form',{name:'Size by inside dimensions'});
  return {
    ...fitModes(form),
    select:page.getByRole('combobox',{name:'Size by',exact:true}),
    width:form.getByRole('textbox',{name:'Width',exact:true}),
    depth:form.getByRole('textbox',{name:'Depth',exact:true}),
    apply:form.getByRole('button',{name:'Set width and depth'}),
    hint:form.getByRole('status'),
  };
}

export function fitModes(form){
  return {
    outsideMode:form.getByRole('radio',{name:'Outside size'}),
    wallMode:form.getByRole('radio',{name:'Wall',exact:true}),
    thickness:form.getByRole('button',{name:'Set thickness'}),
  };
}

// Both containers start with 3 mm walls. Exercise each limiting span
// separately, then check the accepted floor, history and pin.
export async function checkWallFit(page,fit,original,measure){
  const {width,outsideMode,wallMode,thickness,hint,select}=fit;
  const other=fit.depth??fit.height;
  const [maxWidth,maxOther]=fit.depth?[78,48]:[54,42];
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
  const before=await snapshot();
  assert(await outsideMode.isChecked());
  await outsideMode.press('ArrowRight');
  assert(await wallMode.isChecked());
  await width.fill('1');
  await other.fill('1');
  assert.match(await hint.textContent(),/^Wall and floor: 8 mm/);
  for(const [input,max] of [[width,maxWidth],[other,maxOther]]){
    await input.fill(`${max}.001`);
    assert.equal(await input.getAttribute('aria-invalid'),'true');
    assert(await thickness.isDisabled());
    await input.fill(String(max));
    assert.match(await hint.textContent(),/^Wall and floor: 1 mm/);
    await input.fill('1');
  }
  await width.fill(fit.depth?'76.125':'52.125');
  assert.match(await hint.textContent(),/^Wall and floor: 1.937 mm/);
  await width.fill(fit.depth?'74':'50');
  await other.fill(fit.depth?'44':'40');
  assert.match(await hint.textContent(),/^Already set/);
  assert(await thickness.isDisabled());
  await width.fill(fit.depth?'76':'52');
  await select.selectOption(fit.depth?'area':'capacity');
  await select.selectOption('inside');
  assert(await wallMode.isChecked());
  assert.equal(await hint.textContent(),fit.depth
    ? 'Wall and floor: 2 mm.\nInside: 76 × 46 mm (3496 mm²).'
    : 'Wall and floor: 2 mm.\nInside: 52 × 52 × 41 mm (110.864 mL).');
  assert.deepEqual(await snapshot(),before);
  await width.press('Enter');
  const thin=await measure(page,{...original,wall:2},original.revision);
  assert(await thickness.isDisabled());
  assert.deepEqual((await comparison(page)).changes[0],['Wall thickness','3 mm → 2 mm']);
  await width.fill('40');
  await other.fill(fit.depth?'42':'39');
  assert.equal(await hint.textContent(),fit.depth
    ? 'Wall and floor: 4 mm.\nInside: 72 × 42 mm (3024 mm²).'
    : 'Wall and floor: 4 mm.\nInside: 48 × 48 × 39 mm (89.856 mL).');
  await thickness.click();
  const thick=await measure(page,{...original,wall:4},thin.revision);
  await step(page,'Undo',thin.revision);
  await measure(page,thin);
  assert(await thickness.isEnabled());
  await step(page,'Redo',thick.revision);
  await measure(page,thick);
  assert(await thickness.isDisabled());
  await restorePin(page);
  await measure(page,original);
  assert(await wallMode.isChecked());
  await outsideMode.check();
  return [thin,thick];
}

async function checkFit(page,original){
  const {select,width,depth,apply,hint}=trayFit(page);
  const area=traySizing(page);
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
  const before=await snapshot();
  assert.equal(await select.inputValue(),'area');
  await select.selectOption({label:'Inside dimensions'});
  assert.equal(await width.inputValue(),'');
  assert.equal(await depth.inputValue(),'');
  assert(await apply.isDisabled());
  for(const text of ['-','1e2','0','0.0001','154.001','4294967.295']){
    await width.fill(text);
    assert.equal(await width.getAttribute('aria-invalid'),'true');
    assert.equal(await depth.getAttribute('aria-invalid'),'false');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/0.001 to 154 mm/);
  await width.fill('154');
  assert(await apply.isDisabled());
  await depth.fill('114.001');
  assert.equal(await depth.getAttribute('aria-invalid'),'true');
  assert.match(await hint.textContent(),/0.001 to 114 mm/);
  await depth.fill('114');
  assert.equal(await hint.textContent(),'Outside: 160 × 120 mm.\nInside: 154 × 114 mm (17556 mm²).');
  await width.fill('0.001');
  await depth.fill('45');
  assert.equal(await hint.textContent(),'Outside: 20 × 51 mm.\nInside: 14 × 45 mm (630 mm²).');
  await width.fill('74');
  await depth.fill('44');
  assert.match(await hint.textContent(),/Already set/);
  assert(await apply.isDisabled());
  await width.fill('24');
  await depth.fill('24.999');
  assert.match(await hint.textContent(),/at least 600 mm²/);
  assert(await apply.isDisabled());
  for(const input of [width,depth])assert.equal(await input.getAttribute('aria-invalid'),'true');
  await depth.fill('25');
  await select.selectOption('area');
  assert.equal(await area.target.inputValue(),'4006.25');
  assert(await area.widthMode.isChecked());
  await select.selectOption('inside');
  assert.equal(await width.inputValue(),'24');
  assert.equal(await depth.inputValue(),'25');
  assert.deepEqual(await snapshot(),before);
  await depth.press('Enter');
  const compact=await tray(page,{...original,width:30,depth:31},original.revision);
  assert.equal(compact.area,600);
  assert(await apply.isDisabled());
  // Changing just the width here would leave a 500 mm² floor. Submit
  // the two new dimensions together and traverse them as a single edit.
  await width.fill('20');
  assert(await apply.isDisabled());
  await depth.fill('30');
  await apply.click();
  const tall=await tray(page,{...original,width:26,depth:36},compact.revision);
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','80 mm → 26 mm'],['Outside depth','50 mm → 36 mm'],
    ['Inside width','74 mm → 20 mm'],['Inside depth','44 mm → 30 mm'],
    ['Floor area','3256 mm² → 600 mm²'],
  ]);
  await step(page,'Undo',compact.revision);
  await tray(page,compact);
  assert(await apply.isEnabled());
  await step(page,'Redo',tall.revision);
  await tray(page,tall);
  assert(await apply.isDisabled());
  await restorePin(page);
  await tray(page,original);
  assert.equal(await hint.textContent(),'Outside: 26 × 36 mm.\nInside: 20 × 30 mm (600 mm²).');
  const walls=await checkWallFit(page,trayFit(page),original,tray);
  await select.selectOption('area');
  return [compact,tall,...walls];
}

async function checkSizing(page,original){
  const {target,widthMode,depthMode,wallMode,apply,hint}=traySizing(page);
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
  const before=await snapshot();
  assert(await widthMode.isChecked());
  assert(await apply.isDisabled());
  for(const text of ['-','1e3','599.999','600.0001','6776.001']){
    await target.fill(text);
    assert.equal(await target.getAttribute('aria-invalid'),'true');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/600 to 6776 mm² for this depth/);
  await widthMode.press('ArrowRight');
  assert(await depthMode.isChecked());
  assert.equal(await target.inputValue(),'6776.001');
  assert.equal(await target.getAttribute('aria-invalid'),'false');
  assert(await apply.isEnabled());
  for(const [mode,limit,minHint,maxHint,midHint] of [
    [widthMode,6776,'Outside width: 20 mm · 616','Outside width: 160 mm · 6776','Outside width: 85.546 mm · 3500.024'],
    [depthMode,8436,'Outside depth: 20 mm · 1036','Outside depth: 120 mm · 8436','Outside depth: 53.298 mm · 3500.052'],
    [wallMode,3744,'Wall thickness: 8 mm · 2176','Wall thickness: 1 mm · 3744','Wall thickness: 1.983 mm · 3500.149156'],
  ]){
    await mode.check();
    for(const [value,expected] of [[600,minHint],[limit,maxHint],[3500,midHint]]){
      await target.fill(String(value));
      assert.equal(await hint.textContent(),`${expected} mm²`);
      assert(await apply.isEnabled());
    }
    await target.fill(`${limit}.001`);
    assert(await apply.isDisabled());
    await target.fill('3256');
    assert.match(await hint.textContent(),/Already set/);
    assert(await apply.isDisabled());
  }
  assert.deepEqual(await snapshot(),before);
  await widthMode.check();
  await target.fill('3701.5');
  await target.press('Enter');
  const wide=await tray(page,{width:90.125,depth:50,wall:3},original.revision);
  assert(await apply.isDisabled());
  await depthMode.check();
  await target.fill('4542.75');
  assert.equal(await apply.textContent(),'Set depth');
  await apply.click();
  const deep=await tray(page,{...wide,depth:60},wide.revision);
  assert.deepEqual((await comparison(page)).changes.at(-1),['Floor area','3256 mm² → 4542.75 mm²']);
  await step(page,'Undo',wide.revision);
  await tray(page,wide);
  assert(await depthMode.isChecked());
  assert(await apply.isEnabled());
  await step(page,'Redo',deep.revision);
  await tray(page,deep);
  assert(await apply.isDisabled());
  await wallMode.check();
  await target.fill('4006.25');
  await apply.click();
  const thick=await tray(page,{...deep,wall:5},deep.revision);
  assert.equal(thick.area,4006.25);
  await restorePin(page);
  await tray(page,original);
  assert(await wallMode.isChecked());
  assert.match(await hint.textContent(),/600 to 3744 mm² for this outside width and depth/);
  await widthMode.check();
  return [wide,deep,thick];
}

export async function checkTray(page,dir){
  const samples=[];
  const sample=async values=>samples.push(await tray(page,values,samples.at(-1)?.revision));
  const defaults={width:80,depth:50,wall:3};
  const edited={...defaults,wall:5.125};
  const compact={width:30,depth:31,wall:3};
  const wall=page.locator('input[name="/wall"]');
  const depth=page.locator('input[name="/depth"]');
  const outputs=page.locator('#derived-dimensions output');
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Open tray'});
  await sample(defaults);
  await pin(page);
  const sized=await checkSizing(page,samples[0]);
  sized.push(...await checkFit(page,samples[0]));
  const {target,apply,wallMode,hint}=traySizing(page);
  await wall.fill('5');
  await sample({...defaults,wall:5});
  assert.deepEqual((await comparison(page)).changes,[
    ['Wall thickness','3 mm → 5 mm'],['Inside width','74 mm → 70 mm'],
    ['Inside depth','44 mm → 40 mm'],['Floor area','3256 mm² → 2800 mm²'],
  ]);
  await overlay(page,true);
  await page.screenshot({path:`${dir}/tray.png`});
  await wall.fill('5.125');
  await sample(edited);
  await downloadConfig(page,dir,'tray',edited);
  await step(page,'Undo',samples[1].revision);
  await tray(page,{...defaults,wall:5});
  await step(page,'Redo',samples[2].revision);
  await tray(page,edited);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Compact'});
  await sample(compact);
  assert.equal(samples.at(-1).area,600);
  await target.fill('600');
  assert(await apply.isDisabled());
  await depth.fill('30');
  await page.locator('[data-path="/wall"] [data-finding="microcad.clearance"]').filter({hasText:'600 mm²'}).waitFor();
  assert.deepEqual(await outputs.allTextContents(),['—','—','—']);
  assert(await target.isDisabled());
  assert(await wallMode.isDisabled());
  assert(await trayFit(page).select.isDisabled());
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  await restore(page);
  await tray(page,compact);
  assert.match(await hint.textContent(),/Already set/);
  await compareFile(page,`${dir}/tray.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes.at(-1),['Floor area','2772.5625 mm² → 600 mm²']);
  const pinned=await restorePin(page);
  await tray(page,edited);
  // Both inside dimensions round to their defaults. Multiplying the
  // displayed numbers would incorrectly restore the default area too.
  await wall.fill('3.0000002');
  const fine=await displayedMesh(page,'tray',pinned);
  assert.deepEqual(await outputs.allTextContents(),['74 mm','44 mm','3255.999953 mm²']);
  await target.fill('3256');
  assert.equal(await hint.textContent(),'Outside width: 80.001 mm · 3256.043953 mm²');
  await target.fill('6776');
  assert.match(await hint.textContent(),/600 to 6775.999 mm²/);
  await target.fill('6775.999');
  assert(await apply.isEnabled());
  const fit=trayFit(page);
  await fit.select.selectOption('inside');
  await fit.width.fill('74');
  await fit.depth.fill('44');
  assert.equal(await fit.hint.textContent(),'Outside: 80.001 × 50.001 mm.\nInside: 74.001 × 44.001 mm (3256.117954 mm²).');
  await fit.width.fill('154');
  assert.match(await fit.hint.textContent(),/0.001 to 153.999 mm/);
  // (31.032 − 7.032) × (32.032 − 7.032) falls just below 600 in
  // binary64. The whole-micron floor fits exactly, including in µcad.
  await wall.fill('3.516');
  const changed=await displayedMesh(page,'tray',fine.revision);
  await fit.width.fill('24');
  await fit.depth.fill('25');
  assert.equal(await fit.hint.textContent(),'Outside: 31.032 × 32.032 mm.\nInside: 24 × 25 mm (600 mm²).');
  await fit.apply.click();
  const exact=await displayedMesh(page,'tray',changed.revision);
  assert.deepEqual(await outputs.allTextContents(),['24 mm','25 mm','600 mm²']);
  const floor=exact.points.filter(p=>Math.fround(p[2])===Math.fround(3.516));
  assert.deepEqual(new Set(floor.map(([x,y])=>`${x},${y}`)),new Set(['-12,-12.5','-12,12.5','12,-12.5','12,12.5']));
  assert(await fit.apply.isDisabled());
  await fit.wallMode.check();
  await fit.width.fill('1');
  await fit.depth.fill('1');
  assert.equal(await fit.hint.textContent(),
    'Already set. Wall and floor: 3.516 mm.\nInside: 24 × 25 mm (600 mm²). The floor needs at least 600 mm².');
  assert(await fit.thickness.isDisabled());
  // A fixed width just below 31.032 mm leaves less than 600 mm² with
  // 3.516 mm walls. The displayed width alone cannot distinguish it.
  await wall.fill('1');
  const thin=await displayedMesh(page,'tray',exact.revision);
  await page.locator('input[name="/width"]').fill('31.0319998');
  const precise=await displayedMesh(page,'tray',thin.revision);
  assert.equal(await fit.hint.textContent(),
    'Wall and floor: 3.515 mm.\nInside: 24.002 × 25.002 mm (600.097999 mm²). The floor needs at least 600 mm².');
  await fit.thickness.click();
  await displayedMesh(page,'tray',precise.revision);
  assert(await fit.thickness.isDisabled());
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='tray'));
  assert.equal(jobs.length,19);
  assert.deepEqual(jobs.slice(-4).map(j=>[j.width,j.depth,j.wall]),[
    [31.032,32.032,3.516],[31.032,32.032,1],[31.0319998,32.032,1],[31.0319998,32.032,3.515],
  ]);
  assert.deepEqual(jobs.slice(1,4).map(j=>[j.width,j.depth,j.wall]),[[90.125,50,3],[90.125,60,3],[90.125,60,5]]);
  assert.deepEqual(jobs.slice(4,6).map(j=>[j.width,j.depth,j.wall]),[[30,31,3],[26,36,3]]);
  assert.deepEqual(jobs.slice(6,8).map(j=>[j.width,j.depth,j.wall]),[[80,50,2],[80,50,4]]);
  for(const job of jobs)assert.deepEqual(Object.keys(job).sort(),['depth','id','revision','wall','width']);
  return [samples[0],...sized,...samples.slice(1)];
}
