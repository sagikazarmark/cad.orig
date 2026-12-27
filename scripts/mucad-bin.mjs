import assert from 'node:assert/strict';
import {cavity,checkWallFit,fitModes} from './mucad-tray.mjs';
import {downloadConfig} from './mucad-config.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,comparison,compareFile,restorePin,paused} from './mucad-compare.mjs';
import {step} from './mucad-history.mjs';
import {overlay} from './mucad-overlay.mjs';

export function sizing(page){
  const form=page.getByRole('form',{name:'Size by capacity'});
  return {
    target:form.getByRole('textbox',{name:'Minimum capacity (mL)'}),
    heightMode:form.getByRole('radio',{name:'Height'}),
    widthMode:form.getByRole('radio',{name:'Width'}),
    wallMode:form.getByRole('radio',{name:'Wall',exact:true}),
    apply:form.getByRole('button',{name:/^Set (height|width|thickness)$/}),
    hint:form.getByRole('status'),
  };
}

export function binFit(page){
  const form=page.getByRole('form',{name:'Size by inside dimensions'});
  return {
    ...fitModes(form),
    select:page.getByRole('combobox',{name:'Size by',exact:true}),
    width:form.getByRole('textbox',{name:'Width',exact:true}),
    height:form.getByRole('textbox',{name:'Height',exact:true}),
    apply:form.getByRole('button',{name:'Set width and height'}),
    hint:form.getByRole('status'),
  };
}

async function checkFit(page,original){
  const {select,width,height,apply,hint}=binFit(page);
  const capacity=sizing(page);
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
  const before=await snapshot();
  assert.equal(await select.inputValue(),'capacity');
  await select.selectOption({label:'Inside dimensions'});
  assert.equal(await width.inputValue(),'');
  assert.equal(await height.inputValue(),'');
  assert(await apply.isDisabled());
  for(const text of ['0','1e2','0.0001','114.001']){
    await width.fill(text);
    assert.equal(await width.getAttribute('aria-invalid'),'true');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/inside width from 0.001 to 114 mm/);
  await width.fill('114');
  assert(await apply.isDisabled());
  await height.fill('97.001');
  assert.equal(await width.getAttribute('aria-invalid'),'false');
  assert.equal(await height.getAttribute('aria-invalid'),'true');
  assert.match(await hint.textContent(),/inside height from 0.001 to 97 mm/);
  assert(await apply.isDisabled());
  for(const [w,h,expected] of [
    ['114','97','Outside: 120 × 120 × 100 mm.\nInside: 114 × 114 × 97 mm (1260.612 mL).'],
    ['1','60','Outside: 20 × 20 × 63 mm.\nInside: 14 × 14 × 60 mm (11.76 mL).'],
    ['40','1','Outside: 46 × 46 × 10 mm.\nInside: 40 × 40 × 7 mm (11.2 mL).'],
    ['60','45','Outside: 66 × 66 × 48 mm.\nInside: 60 × 60 × 45 mm (162 mL).'],
  ]){
    await width.fill(w);
    await height.fill(h);
    assert.equal(await hint.textContent(),expected);
    assert(await apply.isEnabled());
  }
  await width.fill('50');
  await height.fill('40');
  assert.match(await hint.textContent(),/Already set/);
  assert(await apply.isDisabled());
  await width.fill('20');
  await height.fill('24.999');
  assert.match(await hint.textContent(),/at least 10 mL/);
  assert(await apply.isDisabled());
  for(const input of [width,height])assert.equal(await input.getAttribute('aria-invalid'),'true');
  await width.fill('25');
  await height.fill('16');
  await select.selectOption('capacity');
  assert.equal(await capacity.target.inputValue(),'');
  await select.selectOption('inside');
  assert.equal(await width.inputValue(),'25');
  assert.equal(await height.inputValue(),'16');
  assert.deepEqual(await snapshot(),before);
  await height.press('Enter');
  const squat=await bin(page,{...original,side:31,height:19},original.revision);
  assert.equal(squat.capacity,10000);
  assert(await apply.isDisabled());
  // Narrowing the base alone would leave 6.4 mL. Change both dimensions
  // in one submission and cross the same boundary in one undo.
  await width.fill('20');
  assert(await apply.isDisabled());
  await height.fill('25');
  await apply.click();
  const narrow=await bin(page,{...original,side:26,height:28},squat.revision);
  assert.equal(narrow.capacity,10000);
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','56 mm → 26 mm'],['Outside height','43 mm → 28 mm'],
    ['Inside width','50 mm → 20 mm'],['Inside height','40 mm → 25 mm'],
    ['Floor area','2500 mm² → 400 mm²'],['Capacity','100000 mm³ → 10000 mm³'],
  ]);
  await step(page,'Undo',squat.revision);
  await bin(page,squat);
  assert(await apply.isEnabled());
  await step(page,'Redo',narrow.revision);
  await bin(page,narrow);
  assert(await apply.isDisabled());
  await restorePin(page);
  await bin(page,original);
  assert.equal(await hint.textContent(),'Outside: 26 × 26 × 28 mm.\nInside: 20 × 20 × 25 mm (10 mL).');
  const walls=await checkWallFit(page,binFit(page),original,bin);
  await select.selectOption('capacity');
  return [squat,narrow,...walls];
}

async function checkTargets(page){
  const {target,apply,hint,heightMode,widthMode,wallMode}=sizing(page);
  const snapshot=()=>page.evaluate(()=>{
    const root=document.querySelector('main').dataset;
    return [root.revision,root.edit,root.positions,window.jobs.length];
  });
  const before=await snapshot();
  assert(await heightMode.isChecked());
  assert(await apply.isDisabled());
  for(const text of ['-','NaN','1e2','10.0001','1.2.3','9.999','242.501']){
    await target.fill(text);
    assert.equal(await target.getAttribute('aria-invalid'),'true');
    assert(await apply.isDisabled());
  }
  assert.match(await hint.textContent(),/10 to 242.5 mL/);
  // The same target fits by widening the base at the current height.
  await heightMode.press('ArrowRight');
  assert(await widthMode.isChecked());
  assert.equal(await target.inputValue(),'242.501');
  assert.equal(await target.getAttribute('aria-invalid'),'false');
  assert.equal(await apply.textContent(),'Set width');
  assert(await apply.isEnabled());
  await target.fill('519.841');
  assert.match(await hint.textContent(),/10 to 519.84 mL for this height/);
  assert(await apply.isDisabled());
  for(const [text,expected] of [
    ['10','21.812 mm · 10.000774 mL'],['519.84','120 mm · 519.84 mL'],
    ['100.001','56.001 mm · 100.004 mL'],['125','61.902 mm · 125.001344 mL'],
  ]){
    await target.fill(text);
    assert.equal(await hint.textContent(),`Outside width: ${expected}`);
    assert(await apply.isEnabled());
  }
  await widthMode.press('ArrowRight');
  assert(await wallMode.isChecked());
  assert.equal(await apply.textContent(),'Set thickness');
  assert.equal(await target.inputValue(),'125');
  assert.match(await hint.textContent(),/10 to 122.472 mL for this outside width and height/);
  assert(await apply.isDisabled());
  for(const [text,expected] of [
    ['10','8 mm · 56 mL'],['56','8 mm · 56 mL'],['56.001','7.999 mm · 56.0072 mL'],
    ['90','3.985 mm · 90.002958 mL'],['100.001','2.999 mm · 100.0105 mL'],
    ['122.472','1 mm · 122.472 mL'],
  ]){
    await target.fill(text);
    assert.equal(await hint.textContent(),`Wall thickness: ${expected}`);
    assert(await apply.isEnabled());
  }
  await target.fill('122.473');
  assert(await apply.isDisabled());
  await target.fill('125');
  await heightMode.check();
  assert.equal(await hint.textContent(),'Outside height: 53 mm · 125 mL');
  assert.equal(await apply.textContent(),'Set height');
  assert(await page.getByRole('button',{name:'Download JSON'}).isEnabled());
  await target.fill('100');
  assert.match(await hint.textContent(),/Already set/);
  assert(await apply.isDisabled());
  for(const [text,expected] of [
    ['10','10 mm · 17.5 mL'],['242.5','100 mm · 242.5 mL'],
    ['100.001','43.001 mm · 100.0025 mL'],['125','53 mm · 125 mL'],
  ]){
    await target.fill(text);
    assert.equal(await hint.textContent(),`Outside height: ${expected}`);
    assert(await apply.isEnabled());
  }
  assert.deepEqual(await snapshot(),before);
  await target.press('Enter');
}

export async function bin(page,{side,height,wall},after){
  const {revision,insideHeight,area,capacity,volume}=await cavity(page,'bin',
    {width:side,depth:side,height,wall},after);
  assert(capacity>=10000);
  const output=name=>page.getByRole('status',{name,exact:true}).textContent();
  assert.equal(await output('Inside height'),`${insideHeight} mm`);
  assert.equal(await output('Capacity'),`${capacity} mm³`);
  assert.deepEqual(await page.locator('#derived-dimensions p').allTextContents(),[
    'Outside width − 2 × Wall thickness','Outside height − Wall thickness',
    'Inside width × Inside width','Floor area × Inside height',
  ]);
  return {revision,side,height,wall,area,capacity,volume};
}

async function checkWalls(page,wide,previous){
  const {target,apply,hint,wallMode}=sizing(page);
  await pin(page,true);
  await wallMode.check();
  assert(await apply.isDisabled());
  assert.match(await hint.textContent(),/Already set/);
  await target.fill('150.528');
  await target.press('Enter');
  const thick={...wide,wall:5};
  const result=await bin(page,thick,previous);
  assert.equal(await page.locator('input[name="/wall"]').inputValue(),'5');
  const diff=await comparison(page);
  assert.deepEqual(diff.measures.map(row=>row[2]),['0.00','0.00','0.00','+29472.00']);
  assert.deepEqual(diff.changes,[
    ['Wall thickness','3 mm → 5 mm'],['Inside width','60 mm → 56 mm'],
    ['Inside height','50 mm → 48 mm'],['Floor area','3600 mm² → 3136 mm²'],
    ['Capacity','180000 mm³ → 150528 mm³'],
  ]);
  await step(page,'Undo',previous);
  await bin(page,wide);
  assert(await wallMode.isChecked());
  assert(await apply.isEnabled());
  await step(page,'Redo',result.revision);
  await bin(page,thick);
  assert(await apply.isDisabled());
  // A larger target must thin the walls and the floor.
  await target.fill('196.044');
  await apply.click();
  const thin=await bin(page,{...wide,wall:2},result.revision);
  assert.equal(thin.capacity,196044);
  return [result,thin];
}

export async function checkBin(page,dir){
  const samples=[];
  const sample=async (values,after=samples.at(-1)?.revision)=>samples.push(await bin(page,values,after));
  const defaults={side:56,height:43,wall:3},tall={...defaults,height:53};
  const edited={...tall,wall:3.25},small={side:26,height:28,wall:3};
  const height=page.locator('input[name="/height"]'),wall=page.locator('input[name="/wall"]');
  const outputs=page.locator('#derived-dimensions output');
  const {target,apply,hint,heightMode,widthMode,wallMode}=sizing(page);
  await page.getByRole('combobox',{name:'Model',exact:true}).selectOption({label:'Square bin'});
  await sample(defaults);
  await pin(page);
  const fitted=await checkFit(page,samples[0]);
  await checkTargets(page);
  await sample(tall);
  assert.equal(await height.inputValue(),'53');
  assert(await apply.isDisabled());
  await step(page,'Undo',samples[0].revision);
  await bin(page,defaults);
  assert(await apply.isEnabled());
  await step(page,'Redo',samples[1].revision);
  await bin(page,tall);
  const diff=await comparison(page);
  assert.deepEqual(diff.changes,[
    ['Outside height','43 mm → 53 mm'],['Inside height','40 mm → 50 mm'],
    ['Capacity','100000 mm³ → 125000 mm³'],
  ]);
  assert.deepEqual(diff.measures.at(-1),['Volume (mm³)','34848.00','+6360.00']);
  await overlay(page,true);
  await page.screenshot({path:`${dir}/bin.png`});
  await wall.fill('3.25');
  await sample(edited);
  assert.equal(await hint.textContent(),'Outside height: 54.266 mm · 125.001954 mL');
  await downloadConfig(page,dir,'bin',edited);
  await step(page,'Undo',samples[1].revision);
  await bin(page,tall);
  await step(page,'Redo',samples[2].revision);
  await bin(page,edited);
  await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Small bin'});
  await sample(small);
  assert.equal(samples.at(-1).capacity,10000);
  assert(await apply.isDisabled());
  await target.fill('10');
  assert.match(await hint.textContent(),/Already set/);
  await height.fill('27.999');
  await page.locator('[data-path="/height"] [data-finding="microcad.clearance"]').filter({hasText:'10,000 mm³'}).waitFor();
  await paused(page);
  assert(await binFit(page).select.isDisabled());
  assert(await target.isDisabled());
  assert(await widthMode.isDisabled());
  assert(await wallMode.isDisabled());
  assert.deepEqual(await outputs.allTextContents(),['—','—','—','—']);
  assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
  await restore(page);
  await bin(page,small);
  await compareFile(page,`${dir}/bin.mucad-config.json`);
  assert.deepEqual((await comparison(page)).changes.at(-1),['Capacity','121899.9375 mm³ → 10000 mm³']);
  const revision=await restorePin(page);
  await bin(page,edited);
  // Rounded floor area and height would give exactly 125000 mm³.
  await wall.fill('3.000000002');
  const precise=await displayedMesh(page,'bin',revision);
  assert.deepEqual(await outputs.allTextContents(),['50 mm','50 mm','2500 mm²','124999.999975 mm³']);
  await target.fill('125');
  assert.equal(await hint.textContent(),'Outside height: 53.001 mm · 125.0025 mL');
  await widthMode.check();
  assert.equal(await hint.textContent(),'Outside width: 56.001 mm · 125.005 mL');
  await heightMode.check();
  // Supersede a real sizing result while it is in flight.
  await wall.fill('3');
  await sample(tall,precise.revision);
  await target.fill('72.5');
  await apply.click();
  await page.waitForFunction(()=>window.release);
  assert(await binFit(page).select.isDisabled());
  assert(await target.isDisabled());
  assert(await apply.isDisabled());
  assert(await widthMode.isDisabled());
  assert(await wallMode.isDisabled());
  assert.deepEqual(await outputs.allTextContents(),['—','—','—','—']);
  await height.fill('43');
  await sample(defaults);
  await page.evaluate(async ()=>{
    window.release();delete window.release;
    await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())));
  });
  assert.deepEqual(await bin(page,defaults),samples.at(-1));
  await step(page,'Undo',samples.at(-2).revision);
  await bin(page,tall);
  await pin(page,true);
  await widthMode.check();
  await target.fill('180');
  assert.equal(await hint.textContent(),'Outside width: 66 mm · 180 mL');
  await apply.click();
  const wide={...tall,side:66};
  await sample(wide);
  assert(await apply.isDisabled());
  assert(await widthMode.isChecked());
  assert.equal(await height.inputValue(),'53');
  assert.equal(await wall.inputValue(),'3');
  assert.equal(await page.locator('input[name="/side"]').inputValue(),'66');
  assert.deepEqual((await comparison(page)).changes,[
    ['Outside width','56 mm → 66 mm'],['Inside width','50 mm → 60 mm'],
    ['Floor area','2500 mm² → 3600 mm²'],['Capacity','125000 mm³ → 180000 mm³'],
  ]);
  await step(page,'Undo',samples.at(-3).revision);
  await bin(page,tall);
  assert(await widthMode.isChecked());
  assert(await apply.isEnabled());
  await step(page,'Redo',samples.at(-1).revision);
  await bin(page,wide);
  samples.push(...await checkWalls(page,wide,samples.at(-1).revision));
  const fit=binFit(page);
  await fit.select.selectOption('inside');
  // Two 3.0005 mm walls fit on the micron grid. The floor alone needs
  // rounding up, and the spare half micron contributes to capacity.
  await wall.fill('3.0005');
  const fractional=await displayedMesh(page,'bin',samples.at(-1).revision);
  await fit.width.fill('60');
  await fit.height.fill('45');
  assert.equal(await fit.hint.textContent(),'Outside: 66.001 × 66.001 × 48.001 mm.\nInside: 60 × 60 × 45.0005 mm (162.0018 mL).');
  // A binary64 product just below 10000 is exactly 10 mL on the grid.
  await wall.fill('6.016');
  const changed=await displayedMesh(page,'bin',fractional.revision);
  await fit.width.fill('20');
  await fit.height.fill('25');
  assert.equal(await fit.hint.textContent(),'Outside: 32.032 × 32.032 × 31.016 mm.\nInside: 20 × 20 × 25 mm (10 mL).');
  await fit.apply.click();
  const exact=await displayedMesh(page,'bin',changed.revision);
  assert.deepEqual(await outputs.allTextContents(),['20 mm','25 mm','400 mm²','10000 mm³']);
  const floor=exact.points.filter(p=>Math.fround(p[2])===Math.fround(6.016));
  assert.deepEqual(new Set(floor.map(([x,y])=>`${x},${y}`)),new Set(['-10,-10','-10,10','10,-10','10,10']));
  assert(await fit.apply.isDisabled());
  await fit.wallMode.check();
  await fit.width.fill('1');
  await fit.height.fill('1');
  assert.equal(await fit.hint.textContent(),
    'Already set. Wall and floor: 6.016 mm.\nInside: 20 × 20 × 25 mm (10 mL). The bin needs at least 10 mL.');
  assert(await fit.thickness.isDisabled());
  await wall.fill('1');
  const thin=await displayedMesh(page,'bin',exact.revision);
  await height.fill('31.0159998');
  const shorter=await displayedMesh(page,'bin',thin.revision);
  assert.equal(await fit.hint.textContent(),
    'Wall and floor: 6.015 mm.\nInside: 20.002 × 20.002 × 25.001 mm (10.0024 mL). The bin needs at least 10 mL.');
  await fit.thickness.click();
  await displayedMesh(page,'bin',shorter.revision);
  assert(await fit.thickness.isDisabled());
  const jobs=await page.evaluate(()=>window.jobs.filter(j=>j.id==='bin'));
  assert.deepEqual(jobs.slice(0,-3).map(j=>j.height),[43,19,28,43,43,53,53,28,27.999,53,53,53,32,43,53,53,53,53,53,31.016]);
  assert.deepEqual(jobs.slice(1,5).map(j=>[j.side,j.wall]),[[31,3],[26,3],[56,2],[56,4]]);
  assert.deepEqual(jobs.slice(-9,-3).map(j=>[j.side,j.wall]),[[66,3],[66,5],[66,2],[66,3.0005],[66,6.016],[32.032,6.016]]);
  assert.deepEqual(jobs.slice(-3).map(j=>[j.side,j.height,j.wall]),[
    [32.032,31.016,1],[32.032,31.0159998,1],[32.032,31.0159998,6.015],
  ]);
  for(const job of jobs)assert.deepEqual(Object.keys(job).sort(),['height','id','revision','side','wall']);
  return [samples[0],...fitted,...samples.slice(1)];
}
