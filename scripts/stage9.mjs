// Regression controls for the local dimension table, before a document exists.
import assert from 'node:assert/strict';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve,session} from './browser05.mjs';
const dir=process.argv[2];
mkdirSync(dir);
const server=await serve(process.env.DIST);
const {page:p,browser,errors}=await session({noGpu:true});
const report={pass:false,checks:{},errors,browser:browser.version()};
const checks=report.checks;
const id=k=>p.locator('#'+k);
const click=k=>id(k).click();
const fill=(k,v)=>id(k).fill(String(v));
const select=(k,v)=>id(k).selectOption(v);
const shot=name=>p.screenshot({path:join(dir,name+'.png'),animations:'disabled'});
const settle=()=>p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
async function blank(){
  await p.goto(server.root+'/cad-studio/?new&parts&debug&model=solid-part');
  await id('stage-parameters').waitFor();
}
async function submit() {
  await click('part-apply');
  await settle();
  return id('part-apply').isVisible();
}
async function start(text){
  await blank();
  await click('stage-parameters');
  await fill('symbol-0','width');
  await fill('expression-0',text);
  await fill('symbol-1','drive');
  await fill('expression-1','width');
  assert.equal(await submit(),false);
  await click('new-sketch');
}
async function drive() {
  await select('rule-kind','distance_u');
  await select('rule-a','sp1');
  await select('rule-b','sp2');
  await select('rule-value','p2');
  await click('rule-add');
  await p.locator('#draw-solve[data-code=solved]').waitFor();
  await click('draw-finish');
  await id('drawing').waitFor({state:'detached'});
}
// Repair a committed, previously too-short boundary without changing its
// authored coordinates. Ordinary Finish must remain a no-op, even after Undo.
async function repairProfile() {
  const source=JSON.parse(readFileSync('examples/sketch/plate.json','utf8'));
  source.parameters.history[1].op.sketch.profiles=[];
  const short=structuredClone(source);
  short.parameters.parameters[1].expr.literal.value=.05;
  const accepted=async revision=>{
    await p.waitForFunction(revision=>{
      const e=JSON.parse(document.querySelector('main')?.dataset.engine||'{}');
      return e.can_export && e.accepted===e.revision && e.manifest?.revision===e.accepted &&
        document.querySelector('.inputs')?.dataset.revision===String(revision);
    },revision);
    return p.evaluate(()=>{
      const e=JSON.parse(document.querySelector('main').dataset.engine);
      const {revision,undo,redo,command}=document.querySelector('.inputs').dataset;
      return {job:e.accepted,design:e.manifest.configuration,revision,undo,redo,command:JSON.parse(command||'null')};
    });
  };
  const open=async()=>{
    await click('row-outline');
    await click('edit-sketch');
    await p.locator('#draw-contour[data-code=closed]').waitFor();
  };
  const unchanged=async state=>{
    await open();
    await click('draw-finish');
    await id('drawing').waitFor({state:'detached'});
    assert.deepEqual(await accepted(state.revision),state);
    assert(await id('sketch-extrude').isDisabled());
  };
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await accepted(0);
  await id('import').setInputFiles({name:'short.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(short))});
  await id('row-outline').waitFor();
  assert.deepEqual((await accepted(0)).design,short);
  await click('row-outline');
  await click('edit-sketch');
  await id('draw-contour').waitFor();
  assert.notEqual(await id('draw-contour').getAttribute('data-code'),'closed');
  assert.equal(await id('draw-create-profile').count(),0);
  await click('draw-cancel');
  await click('row-width');
  await fill('part-text','80mm');
  await click('part-apply');
  const restored=await accepted(1);
  assert.deepEqual(restored.design,source);
  await unchanged(restored);
  await open();
  checks.profileAction=await id('draw-create-profile').isVisible();
  await shot('profile');
  assert(checks.profileAction);
  await id('draw-create-profile').press('Enter');
  await id('drawing').waitFor({state:'detached'});
  const named=await accepted(2);
  const expected=structuredClone(source);
  const outline=expected.parameters.history[1];
  outline.op.sketch.profiles=[{id:'sr1',edges:['ab','bc','cd','da']}];
  assert.deepEqual(named.design,expected);
  assert.deepEqual(named.command.action,{batch:{edits:[{properties:{id:'outline',op:outline.op}}]}});
  await open();
  assert.equal(await id('draw-create-profile').count(),0);
  await click('draw-cancel');
  await click('part-undo');
  const undone=await accepted(3);
  assert.deepEqual(undone.design,source);
  assert.equal(undone.redo,'1');
  await unchanged(undone);
  await click('part-redo');
  assert.deepEqual((await accepted(4)).design,expected);
  await click('row-outline');
  await click('sketch-extrude');
  await select('profile','sr1');
  await select('direction','positive');
  await id('publish').check();
  await fill('dim-depth','6mm');
  await click('part-apply');
  const result=await accepted(5);
  const output=result.design.parameters.history.at(-1);
  assert.equal(result.design.parameters.root.id,output.id);
  assert.equal(output.op.extrude.profile,'sr1');
  assert.equal(output.op.extrude.direction,'positive');
  const volume=await p.locator('main').evaluate(el=>JSON.parse(el.dataset.engine).manifest.parts[0].volume_mm3);
  assert(Math.abs(volume-24000)<.001);
  checks.committedProfile={named,undone,volume};
}
try {
  await p.setViewportSize({width:390,height:844});
  await blank();
  await click('stage-parameters');
  await fill('symbol-0','width');
  await fill('expression-0','1mm + 1deg');
  await id('expression-0').press('Enter');
  await settle();
  checks.error=await p.evaluate(()=>{
    const el=document.querySelector('[role=alert]');
    const box=el?.getBoundingClientRect();
    return {text:el?.innerText,focus:document.activeElement.id,
      visible:!!box && el.contains(document.elementFromPoint(box.x+box.width/2,box.y+box.height/2))};
  });
  await shot('units');
  await fill('expression-0','80mm');
  const add=p.getByRole('button',{name:'Add row',exact:true});
  checks.ninth=await add.isVisible();
  if(checks.ninth) await add.click();
  checks.blocked=await submit();
  if(checks.blocked) await click('part-cancel');
  await p.setViewportSize({width:1440,height:960});
  await start('5mm');
  await click('draw-line');
  await fill('draw-u2',0);
  await fill('draw-v2',10);
  await click('draw-add');
  await drive();
  await click('stage-parameters');
  await fill('expression-0','-5mm');
  checks.reversed=!await submit();
  if (!checks.reversed) {
    checks.reason=await id('part-error').innerText();
    await fill('expression-0','0mm');
    checks.collapsed=!await submit();
    if (!checks.collapsed) {
      await fill('expression-0','5mm');
      await fill('symbol-1','other');
      checks.renamed=!await submit();
      if (!checks.renamed) await click('part-cancel');
    }
  }
  await shot('direction');
  await blank();
  await click('stage-parameters');
  for (const [i,[symbol,expr]] of [['width','80mm'],['height','50mm'],['drive','width']].entries()) {
    await fill('symbol-'+i,symbol);
    await fill('expression-'+i,expr);
  }
  assert(!await submit());
  await click('new-sketch');
  await click('draw-rectangle');
  await click('draw-add');
  await select('rule-kind','distance_u');
  await select('rule-a','sp1');
  await select('rule-b','sp2');
  await select('rule-value','p3');
  await click('rule-add');
  await p.locator('#draw-solve[data-freedom="7"]').waitFor();
  await click('draw-finish');
  await click('stage-parameters');
  await fill('symbol-0','height');
  await fill('symbol-1','width');
  checks.rebound=!await submit();
  if (!checks.rebound) {
    assert.match(await id('part-error').innerText(),/width/);
    await click('part-cancel');
  }
  await fill('find-operation','extrude');
  await id('find-operation').press('Escape');
  await settle();
  checks.kept=await id('staged-dimensions').isVisible() && await id('add-extrude').isEnabled()
    && await id('find-operation').inputValue()==='';
  await shot('escape');
  await fill('find-operation','extrude');
  await id('find-operation').press('Tab');
  assert.equal(await p.evaluate(()=>document.activeElement.id),'add-extrude');
  await p.keyboard.press('Escape');
  await settle();
  checks.keptResult=await id('staged-dimensions').isVisible() && await id('add-extrude').isEnabled()
    && await id('find-operation').inputValue()==='' && await p.evaluate(()=>document.activeElement.id==='find-operation');
  await shot('escape-result');
  await start('0.05mm');
  await click('draw-rectangle');
  await click('draw-add');
  for (let i=1;i<=4;i++) {
    await select('rule-kind',i%2?'horizontal':'vertical');
    await select('rule-a','sl'+i);
    await click('rule-add');
  }
  await drive();
  assert(await id('add-extrude').isDisabled());
  await click('stage-parameters');
  await fill('expression-0','10mm');
  assert(!await submit());
  await click('new-sketch');
  await p.locator('#draw-contour[data-code=closed]').waitFor();
  await click('draw-finish');
  await id('drawing').waitFor({state:'detached'});
  checks.repaired=await id('add-extrude').isEnabled();
  await shot('repaired');
  await click('part-cancel');
  await p.locator('#new-part:enabled').waitFor();
  await click('new-part');
  await click('stage-parameters');
  checks.empty=await id('symbol-0').inputValue()==='' && !await id('staged-dimensions').count();
  await repairProfile();
  assert.deepEqual(errors,[]);
  assert(!checks.ninth && !checks.blocked && checks.empty);
  assert(!checks.rebound && checks.kept);
  assert(checks.keptResult);
  assert(!checks.reversed && !checks.collapsed && !checks.renamed && checks.repaired);
  assert.match(checks.reason,/sketch\.branch/);
  assert.match(checks.error.text,/Row 1.*param\.units/);
  assert(checks.error.visible && checks.error.focus==='expression-0');
  report.pass=true;
} finally {
  console.log(checks);
  writeFileSync(join(dir,'stage9.json'),JSON.stringify(report,null,2));
  await browser.close();
  server.close();
}
