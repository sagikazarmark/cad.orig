// Black box. Input only via rendered controls; debug attributes are read-only.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const root=process.argv[2], mode=process.argv[3]||'slice';
fs.mkdirSync(root,{recursive:true});
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const context=await browser.newContext({viewport:{width:1440,height:960}});
await context.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
// The historical creation window ends before responsive captures and storage.
// Keep a second, independent trace across page closes for the full tour.
const tour=process.env.TOUR==='1',pages=[];
if(tour)await context.addInitScript(()=>{
  const positions=new WeakMap();
  window.tourEvents=[];
  for(const k of ['click','input','change','keydown','scroll','focusin'])document.addEventListener(k,e=>{
    const el=e.target===document?document.scrollingElement:e.target;
    const distance=k==='scroll'?Math.abs(el.scrollTop-(positions.get(el)||0)):0;
    if(k==='scroll')positions.set(el,el.scrollTop);
    window.tourEvents.push({k,id:el.id||el.tagName,distance,ms:performance.now()});
  },true);
});
async function recordPage(){
  if(tour&&p)pages.push(await p.evaluate(()=>window.tourEvents));
}
let p;
const pageErrors=[];
let narrow=false;
const loc=s=>p.locator(s);
const button=name=>p.getByRole('button',{name,exact:true}).and(loc('button:not(.part-row)'));
let keyboard=false;
// The keyboard tour may observe focus but must reach controls by Tab.
async function tabTo(l){
  await l.waitFor();
  // Headless Chromium can't return through browser chrome after the last
  // focusable element. Use the same reverse route as a keyboard user.
  const reverse=await l.evaluate(el=>{
    // Export temporarily disables itself, leaving the tab origin at Export.
    const origin=document.activeElement===document.body && window.lastTabStop?.isConnected
      ? window.lastTabStop : document.activeElement;
    // On compact layouts the status bar precedes the inspector in tab order.
    const from=origin.closest('.studio > *'),to=el.closest('.studio > *');
    if(from && to && from!==to && getComputedStyle(from.parentElement).readingFlow==='flex-visual'){
      const delta=Number(getComputedStyle(to).order)-Number(getComputedStyle(from).order);
      if(delta)return delta<0;
    }
    return !!(origin.compareDocumentPosition(el)&Node.DOCUMENT_POSITION_PRECEDING);
  });
  for(let i=0;i<130;i++){
    if(await l.evaluate(el=>document.activeElement===el))return;
    await p.keyboard.press(reverse?'Shift+Tab':'Tab');
  }
  throw Error('No keyboard route to '+l);
}
async function click(l){
  if(!keyboard)return l.click();
  await tabTo(l);
  await p.keyboard.press('Enter');
}
async function operation(name){
  if(!await button(name).isVisible())await press('all-operations');
  await click(button(name));
}
async function press(id){
  if(narrow && id.startsWith('row-') && !await loc('.inputs').isVisible())await click(loc('#show-history'));
  await click(loc('#'+id));
}
async function fill(id,x){
  const l=loc('#'+id);
  if(!keyboard)return l.fill(String(x));
  await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
  await tabTo(l);
  await p.keyboard.press('Control+a');await p.keyboard.type(String(x));
  assert.equal(await l.inputValue(),String(x));
}
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const ready=()=>p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
async function open(route=''){
  await recordPage();
  await p?.close();
  p=await context.newPage();
  if(keyboard)await p.addInitScript(()=>{
    document.addEventListener('focusin',event=>{window.lastTabStop=event.target;});
  });
  if(narrow)await p.setViewportSize({width:390,height:844});
  p.on('dialog',d=>d.accept(d.defaultValue()));
  p.on('pageerror',e=>{pageErrors.push(e.name);console.error(e.message.slice(0,200));});
  p.on('console',m=>{if(m.type()==='error')pageErrors.push(m.text().slice(0,200));});
  p.setDefaultTimeout(7500);
  await p.goto(server.root+'/cad-studio/?parts&debug'+route);
  await loc('#projects').waitFor({state:'attached'});
}
async function download(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download'),press(id)]);
  await dl.saveAs(root+'/'+file);
}
async function saveLocal(){
  await press('projects');
  await click(button('New local project'));
  await click(button('Save locally'));
  await saved();
  if(await loc('#close-projects').isVisible())await press('close-projects');
  await ready();
}
async function backup(name){
  await saved();await press('projects');
  await download('backup',name+'.cadproject.json');
  if(await loc('#close-projects').isVisible())await press('close-projects');
}
async function apply(name){
  await press('part-apply');
  await ready();
  if(name)await capture(name);
}
async function dimensions(fields){
  for(const [k,v] of Object.entries(fields))await fill('dim-'+k,v);
}
async function make(kind,fields,name){
  await operation(kind);
  await dimensions(fields);
  await apply(name);
}
async function files(name){
  if(narrow)await press('show-export');
  if(await loc('#target').isVisible())await choose('target','root');
  else assert.equal(await loc('#target').inputValue(),'*');
  for(const ext of ['step','stl','3mf']){
    await choose('format',ext);
    await download('export',name+'.'+ext);
    await ready();
  }
  if(narrow)await press('show-inspector');
}
const log=[];
const write=(file,data)=>fs.writeFileSync(root+'/'+file,JSON.stringify(data,null,2));
async function capture(name){
  const e=await engine();
  const data=await loc('.inputs').evaluate(el=>({...el.dataset}));
  const command=data.command?JSON.parse(data.command):null;
  assert.equal(Number(data.revision),command?command.expected_revision+1:0);
  assert(e.can_export);
  assert.equal(e.manifest.parts.length,1);
  assert.equal(e.manifest.parts[0].id,'root');
  assert.equal(e.accepted,e.revision);
  write(name+'.json',e.manifest.configuration);
  await files(name);
  log.push({name,command,volume:e.manifest.parts[0].volume_mm3,
    error:null,frames:await loc('[data-tool-frame]').allTextContents()});
  write(mode+'.log.json',log);
  console.log(name,log.at(-1).volume);
}
async function formula(id,value,name){
  await press('row-'+id);await fill('part-text',value);await apply(name);
}
async function param(symbol,value,name){
  await click(button('Add parameter'));await fill('part-label',symbol);
  await fill('part-symbol',symbol);await fill('part-text',value);await apply(name);
}
async function action(label,name){
  if(narrow && ['Undo','Redo'].includes(label) && !await loc('.inputs').isVisible())await press('show-history');
  await click(button(label));await ready();await capture(name);
}
async function shot(name,display=false){
  if(display)await p.getByText('Component preview · display only').waitFor();
  else await p.waitForFunction(()=>!document.querySelector('section[data-frame]')||
    JSON.parse(document.querySelector('section[data-frame]').dataset.frame||'{}')?.revision===JSON.parse(document.querySelector('main').dataset.engine).accepted);
  await p.screenshot({path:root+'/'+name+'.png',fullPage:true});
}
async function choose(id,value){
  if(!keyboard)return loc('#'+id).selectOption(value);
  const l=loc('#'+id);
  const index=await l.evaluate((el,v)=>[...el.options].findIndex(o=>o.value===v),value);
  assert(index>=0);
  await tabTo(l);await p.keyboard.press('Space');
  await p.keyboard.press('Home');
  for(let i=0;i<index;i++)await p.keyboard.press('ArrowDown');
  await p.keyboard.press('Enter');
  assert.equal(await l.inputValue(),value);
}
async function cut(type,fields,name,repeat=false){
  await press('row-f1');await click(button('Subtract'));await choose('cutter',type);
  if(repeat)await loc('#repeat').check();
  await dimensions(fields);
  await apply(name);
}
async function plate(){
  await open('&new');await shot('blank');
  await make('Rounded box',{width:'100mm',depth:'60mm',height:'5mm',radius:'4mm'},'stock');
  await press('row-p3');await fill('part-label','Thickness');await fill('part-symbol','thickness');await apply('named');
  await param('inset','8mm','inset');
  await cut('Cylinder',{diameter:'4.5mm',height:'thickness + 2mm',x:'inset - width / 2',y:'inset - depth / 2',
    z:'-1mm',pitch_x:'width - 2 * inset',pitch_y:'depth - 2 * inset'},'plate',true);
  assert.equal(log.at(-1).frames.length,4);
  await shot('plate');
  await press('row-p1');await fill('part-text','width /');
  assert(!(await engine()).can_export);
  await loc('text=expr.syntax').first().waitFor();
  await fill('part-text','120mm');await apply('wide');
  await formula('p6','6mm','diameter');
  await press('row-f5');await action('Suppress','suppressed');
  assert.equal(log.at(-1).frames.length,0);
  await action('Restore','restored');
  assert.equal(log.at(-1).frames.length,4);
  await press('row-f2');const before=await engine();await click(button('Delete'));
  await p.getByText(/ref.missing/).first().waitFor();
  assert.equal((await engine()).revision,before.revision);
  await action('Move up','swapped');
  await press('row-p1');await fill('part-symbol','span');await apply('renamed');
  await action('Undo','undo');await action('Redo','redo');await action('Undo','back');
  await fill('part-label','Overall width');await apply('branch');
  assert(await loc('#part-redo').isDisabled());
  await saveLocal();await open();await saved();await ready();
  await capture('reopened');
  await formula('p6','4.5mm','after');
  await saved();await press('projects');await download('backup','plate.cadproject.json');await press('close-projects');
  await press('prepare');await press('arrange');await press('save-plan');await saved();
  await download('export-plate','planned.3mf');
  await click(button('← Design'));
  await backup('planned');
  await formula('p1','100mm','review');
  await backup('stale');
  await press('prepare');await button('Review and reconcile').waitFor();
  assert(await loc('#export-plate').isDisabled());
  await click(button('Review and reconcile'));
  assert(await loc('#export-plate').isDisabled());
  await click(button('← Design'));
  await action('Undo','revert');
  await backup('equal');
  await press('prepare');await button('Review and reconcile').waitFor();
  assert(await loc('#export-plate').isDisabled());
  await click(button('Review and reconcile'));
  await press('arrange');await press('save-plan');await saved();
  await download('export-plate','reviewed.3mf');
  await click(button('← Design'));await backup('reviewed');
}
async function adapter(){
  const start=Date.now();
  await open('&new');
  await p.evaluate(()=>{
    window.actions={click:0,input:0,keydown:0,scroll:0,focusin:0};
    window.events=[];
    const positions=new WeakMap();
    for(const k of Object.keys(actions))document.addEventListener(k,e=>{
      actions[k]++;
      const el=e.target;
      const distance=k==='scroll'?Math.abs(el.scrollTop-(positions.get(el)||0)):0;
      if(k==='scroll')positions.set(el,el.scrollTop);
      events.push({k,id:el.id||el.className?.toString()?.slice(0,40)||el.tagName,distance,ms:performance.now()});
    },true);
  });
  await make('Rounded box',{width:'140mm',depth:'130mm',height:'5mm',radius:'5mm'},'stock');
  const definitions=Object.entries({foot:'12.5mm',clearance:'0.6mm',across:'95mm',rows:'90.8mm',offset:'0mm',inset:'8mm',rail:'30mm',extra:'1mm'});
  if(process.env.TABLE){
    await click(button('Parameter table'));
    for(const [i,[k,v]] of definitions.entries()){
      await fill('symbol-'+i,k);await fill('expression-'+i,v);
    }
    await apply('dimensions');
  }else for(const [k,v] of definitions) await param(k,v,k);
  await cut('Cylinder',{diameter:'foot + 2 * clearance',height:'height + 2 * extra',x:'-across / 2',y:'offset - rows / 2',z:'-extra',pitch_x:'across',pitch_y:'rows'},'feet',true);
  await press('row-f5');await click(button('Subtract'));await choose('cutter','Cylinder');
  await loc('#repeat').check();
  await dimensions({diameter:'5mm',height:'height + 2 * extra',x:'inset - width / 2',y:'-rail',z:'-extra',pitch_x:'width - 2 * inset',pitch_y:'2 * rail'});
  await apply('round');
  await press('fit');
  await shot('round');
  await formula('p8','90.85mm','pitch');
  await formula('p9','0.475mm','signed');
  await formula('p1','150mm','wide');
  await formula('p3','6mm','thick');
  if(process.env.SLOTS){
    await press('row-f5');await click(button('Subtract'));await choose('cutter','Obround');
    await loc('#repeat').check();
    await dimensions({width:'5mm',length:'12mm',height:'height + 2 * extra',x:'inset - width / 2',y:'-rail',z:'-extra',pitch_x:'width - 2 * inset',pitch_y:'2 * rail'});
    await apply('slots');
    await action('Undo','roundAgain');await action('Redo','slotsAgain');
    assert.equal(log.at(-1).frames.length,8);
  }
  const elapsedMs=Date.now()-start;
  const events=await p.evaluate(()=>window.events);
  write('events.json',events);
  write('actions.json',{...await p.evaluate(()=>actions),elapsedMs,accepted:log.length,
    exportClicks:events.filter(e=>e.k==='click'&&e.id==='export').length,
    distance:events.reduce((a,e)=>a+e.distance,0),errors:log.filter(r=>r.error).length});
  for(const [width,height] of [[1440,960],[1280,800],[390,844]]){
    await p.setViewportSize({width,height});
    for(const theme of ['light','dark']){
      await p.waitForTimeout(300);
      await shot(`${theme}-${width}`);
      await loc('canvas').first().screenshot({path:`${root}/${theme}-${width}-canvas.png`});
      await press('theme');
    }
  }
  await p.setViewportSize({width:1440,height:960});
  await reopen('reopened');
  await press('prepare');await press('arrange');await press('save-plan');await saved();
  await download('export-plate','arranged.3mf');
  await click(button('← Design'));await backup('arranged');
  if(process.env.SNAPSHOTS)await snapshots();
}
async function snapshots(){
  const state=async name=>{
    await ready();
    const m=(await engine()).manifest;
    write(name+'.manifest.json',m);
    await download('save',name+'.json');
    await shot(name);
    return m;
  };
  await press('assembly-snapshot');
  await loc('#extract-part').waitFor();
  const initial=await state('assembly');
  assert.equal(initial.instances.length,1);
  for(const ext of ['step','stl','3mf']){
    await choose('format',ext);await download('export','assembly.'+ext);await ready();
  }
  await click(button('Duplicate'));
  await fill('insert-x','20');
  await press('confirm-insert');
  const shared=await state('shared');
  assert.equal(shared.parts.length,1);
  assert.equal(shared.instances.length,2);
  if(process.env.CONTEXT){
    await loc('input[name=y]').fill('160');await click(button('Apply'));await ready();
    await press('edit-component');await press('fork-edit');await fill('component-p1','140mm');
    await press('preview-component');await loc('#confirm-component:enabled').waitFor();
    await shot('nuc-context',true);await press('confirm-component');
    const changed=await state('nuc-fork');
    assert.equal(changed.parts.length,2);
    assert.deepEqual(changed.configuration.parameters.definitions[0].component,initial.configuration.parameters.definitions[0].component);
    await saved();await open();await saved();await ready();
    assert.deepEqual((await engine()).manifest.configuration,changed.configuration);
    for(const ext of ['step','stl','3mf']){
      await choose('format',ext);await download('export','nuc-fork.'+ext);await ready();
    }
    return;
  }
  await press('extract-part');
  await loc('#row-p1').waitFor();await ready();
  await press('row-p1');await fill('part-text','140mm');await apply();
  await download('save','detached.json');await saved();
  await press('projects');await loc('[data-document]').nth(1).click();
  await press('close-projects');await loc('#replace-1').waitFor();await ready();
  await press('replace-1');
  const replaced=await state('updated');
  assert(replaced.parts[0].volume_mm3<initial.parts[0].volume_mm3);
  await click(button('Undo'));await ready();
  assert.equal((await engine()).manifest.parts[0].volume_mm3,initial.parts[0].volume_mm3);
  await click(button('Redo'));await ready();
  await click(button('Make independent'));await ready();
  await press('replace-0');const fork=await state('fork');
  assert.equal(fork.parts.length,2);
  assert(fork.parts[0].volume_mm3!==fork.parts[1].volume_mm3);
  await click(button('Attach'));
  await choose('child-anchor','part:v2:datum.xy');
  const key=await loc('#parent-anchor').evaluate((el,id)=>[...el.options].find(o=>o.value.includes(`.tool/${id}/1/1:`))?.value,process.env.SLOTS?'f12':'f8');
  assert.match(key,/^part:v2:.*:[0-9a-f]{64}$/);await choose('parent-anchor',key);
  await click(button('Preview alignment'));await button('Confirm attachment').waitFor();
  assert(await loc('#export').isDisabled());
  await click(button('Confirm attachment'));
  const attached=await state('attached');
  if(process.env.TABLE&&process.env.SLOTS){
    await loc('[data-instance="item-1"]').click();
    await press('edit-component');await press('shared-edit');
    await loc('label').filter({hasText:/Suppress .*f13/}).locator('input').check();
    await press('preview-component');
    await p.getByText(/assembly.anchor/).first().waitFor();
    assert(await loc('#export').isDisabled());
    await press('cancel-component');await ready();
    assert.deepEqual((await engine()).manifest.configuration,attached.configuration);
    await loc('[data-instance="first"]').click();
  }
  // Parent is the 140-wide copy at x=20; local tool x=62.
  assert.deepEqual(attached.instances[0].pose.translation,[82,30,-1]);
  await click(button('Detach in place'));
  const free=await state('free');
  assert.deepEqual(attached.instances[0].pose,free.instances[0].pose);
  await backup('snapshots');await open();await saved();await ready();
  assert.deepEqual((await engine()).manifest.configuration,free.configuration);
}
async function profiles(){
  for(const kind of ['Stepped','Tapered']){
    await open('&new');await click(button(kind));
    await fill('dim-head','3mm');await press('part-apply');
    await p.getByText(/shape.profile/).first().waitFor();
    await fill('dim-head','8mm');await apply(kind);
    await open('&new');await make('Box',{width:'40mm',depth:'30mm',height:'6mm'},kind+'Stock');
    await cut(kind,{diameter:'4mm',head:'8mm',height:'height + 2mm',recess:'3mm',x:'0mm',y:'0mm',z:'-1mm'},kind+'Cut');
    await shot(kind);
  }
  await open('&new');
  await make('Box',{width:'48mm',depth:'32mm',height:'6mm'},'blank');
  await make('Obround',{width:'5mm',length:'12mm',height:'8mm'},'tool');
  await make('Translate',{x:'9mm',y:'-5mm',z:'-1mm'},'shift');
  await operation('Mirror');await choose('axis','X');await fill('dim-offset','1mm');await apply('reflected');
  await press('row-f1');await click(button('Subtract'));await choose('port-1','f3');
  await click(button('Add cutter'));await choose('port-2','f4');await apply('pair');
  await press('row-f3');await fill('dim-x','11mm');await apply('linked');
  await shot('linked');
  await reopen('linkedOpen');
}
async function slice(){
  await open('&new');
  await make('Box',{width:'48mm',depth:'32mm',height:'5mm'});
  await press('row-p3');
  await fill('part-text','6mm');
  await apply();
  await saveLocal();
  await open();
  await saved();await ready();
  assert.equal((await engine()).manifest.parts[0].volume_mm3,9216);
  await files('box');
}
async function reopen(name){
  await saveLocal();await open();await saved();await ready();await capture(name);await shot(name);await backup(name);
}
async function other(){
  await open('&new');
  await make('Box',{width:'80mm',depth:'50mm',height:'30mm'},'outer');
  await param('wall','2mm','wall');
  await cut('Box',{width:'width - wall * 2',depth:'depth - wall * 2',height:'height',z:'3mm'},'case');
  await formula('p1','90mm','wider');
  await formula('p4','3mm','walls');
  await reopen('caseOpen');
  await open('&new');
  await make('Box',{width:'48mm',depth:'32mm',height:'6mm'},'plain');
  await cut('Box',{width:'12mm',depth:'8mm',height:'10mm',x:'9mm',y:'-5mm',z:'-2mm'},'window');
  await press('row-f3');await fill('dim-x','-7mm');await apply('shifted');
  await reopen('windowOpen');
  await open('&new');
  await make('Box',{width:'60mm',depth:'40mm',height:'5mm'},'base');
  await operation('Translate');await dimensions({x:'width / 2',y:'depth / 2'});
  await loc('#publish').check();await apply('foot');
  await make('Box',{width:'height',depth:'depth',height:'40mm'},'upright');
  await make('Translate',{x:'height / 2',y:'depth / 2'},'web');
  await operation('Union');await choose('port-0','f2');await choose('port-1','f4');await apply('joined');
  await make('Cylinder',{diameter:'5mm',height:'height + 2mm'},'drill');
  await make('Translate',{x:'45mm',y:'20mm',z:'-1mm'},'vertical');
  await press('row-f6');await operation('Rotate');await choose('axis','Y');await apply('turned');
  await make('Translate',{x:'-1mm',y:'20mm',z:'28mm'},'horizontal');
  await press('row-f5');await click(button('Subtract'));await choose('port-1','f7');
  await click(button('Add cutter'));await choose('port-2','f9');await apply('bracket');
  await press('row-f6');await fill('dim-diameter','6mm');await apply('larger');
  await press('row-f7');await fill('dim-x','42mm');await apply('moved');
  await reopen('bracketOpen');
}
async function fixture(name){
  await open('&model=solid-part');
  await ready();
  await loc('#import').setInputFiles('examples/solid/'+name+'.json');
  await loc(name==='plate'?'#row-width':'#row-shift').waitFor();
  await ready();
}
async function commonFail(){
  const before=await engine();
  await press('row-shift');await fill('part-text','20mm');await press('part-apply');
  await loc('#part-error').filter({hasText:/overlap.*nonempty solid/}).waitFor();
  assert.equal(await loc('#part-text').inputValue(),'20mm');
  assert.deepEqual((await engine()).manifest,before.manifest);
  assert(await loc('#export').isDisabled());assert(await loc('#prepare').isDisabled());
}
async function handoff(){
  keyboard=true;narrow=mode==='narrow';
  await open('&new');await click(button('Rounded box'));await shot('creation');
  await p.keyboard.press('Escape');
  await fixture('plate');await capture('fixture');
  await press('row-width');await fill('part-text','width /');
  assert.equal(await loc('#part-text').inputValue(),'width /');
  await p.getByText(/expr.syntax/).first().waitFor();
  assert(!(await engine()).can_export);
  await p.keyboard.press('Escape');await ready();
  assert.equal(await loc('#part-text').inputValue(),'100.0mm');
  await fill('part-text','120mm');
  await loc('#part-text').dispatchEvent('keydown',{key:'Enter',isComposing:true,bubbles:true});
  assert.equal(await loc('.inputs').getAttribute('data-revision'),'0');
  await p.keyboard.press('Tab');await shot('shared');
  await p.keyboard.press('Shift+Tab');
  assert.equal(await p.evaluate(()=>document.activeElement.id),'part-text');
  await p.keyboard.press('Enter');
  await loc('#review-edit:focus').waitFor();
  assert.match(await loc('.draft-impact').innerText(),/Affects 4 features: Blank, First, Array, Holes/);
  await p.keyboard.press('Tab');
  await loc('#review-edit summary:focus').waitFor();
  await p.keyboard.press('Space');
  assert.match(await loc('#review-edit details').innerText(),/Blank · width: 100 → 120 mm/);
  await p.keyboard.press('Space');
  await p.keyboard.press('Tab');
  await loc('#part-apply:focus').waitFor();
  await p.keyboard.press('Enter');await ready();
  await capture('keyWide');
  assert.deepEqual(log.at(-1).command,{expected_revision:0,action:{batch:{edits:[{formula:{id:'width',text:'120mm'}}]}}});
  assert.match(await loc('.output').innerText(),/Updated: Blank, First, Array, Holes/);
  await press('row-tool');await click(button('Delete'));
  await p.getByText(/ref.missing/).first().waitFor();
  assert.equal(await loc('.inputs').getAttribute('data-revision'),'1');
  assert.equal(await loc('#row-tool').getAttribute('aria-pressed'),'true');
  assert.equal(await loc('.inputs').getAttribute('data-undo'),'1');
  assert.equal(await loc('.inputs').getAttribute('data-redo'),'0');
  await press('row-holes');await action('Suppress','keySuppressed');assert.equal(log.at(-1).frames.length,0);
  await action('Restore','keyRestore');assert.equal(log.at(-1).frames.length,4);
  await press('row-tool');await click(button('Move up'));await ready();
  await p.waitForFunction(()=>document.activeElement.id==='properties');
  assert.equal(await loc('.part-row').first().getAttribute('id'),'row-tool');
  await capture('keyReorder');
  await saveLocal();await capture('keySession');await press('prepare');await press('arrange');await press('save-plan');await saved();
  await click(button('← Design'));
  await formula('width','100mm','review');
  await action('Undo','keyUndo');
  await press('prepare');await button('Review and reconcile').waitFor();
  assert(await loc('#export-plate').isDisabled());
  await click(button('← Design'));
  await fixture('common');await saveLocal();await capture('common');
  // Invalid intersections stay in the proposal. Repair one and cancel another.
  await commonFail();
  await shot('failure');
  await fill('part-text','side / 2');await apply('commonRepair');
  await action('Undo','commonUndo');
  await commonFail();await press('part-cancel');await ready();
  await action('Redo','commonRedo');
  await formula('shift','5mm','commonReset');await backup('commonReset');
  await open();await saved();await ready();
  assert(await loc('#part-undo').isDisabled());
  await capture('commonOpen');await shot('recovery');
  assert.deepEqual((await engine()).manifest.configuration,JSON.parse(fs.readFileSync(root+'/common.json')));
  await press('restart');await ready();await saved();
  assert(Math.abs((await engine()).manifest.parts[0].volume_mm3-500)<.001);
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
}
async function faults(){
  await context.addInitScript(()=>{
    // Interpose at browser boundaries only. Forward the real request and bytes.
    const tx=IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction=function(...args){
      const t=tx.apply(this,args);
      if(window.holdSave && args[1]==='readwrite'){
        window.holdSave=false;
        t.addEventListener('complete',event=>{
          event.stopImmediatePropagation();
          window.ack=()=>{t.oncomplete(event);delete window.ack;};
        },{once:true});
      }
      if(window.abortNext&&args[1]==='readwrite'){
        window.abortNext=false;
        queueMicrotask(()=>t.abort());
      }
      return t;
    };
    window.Worker=class extends Worker{
      constructor(...args){
        super(...args);
        this.addEventListener('message',e=>{
          const d=e.data;
          if(!d.meta)return;
          const kind=JSON.parse(d.meta).kind;
          if(window.trapNext&&kind==='preview'){
            e.stopImmediatePropagation();window.trapNext=false;
            this.dispatchEvent(new MessageEvent('message',{data:{...d,meta:null,trap:'synthetic trap'}}));
          }else if(window.hold===kind){
            e.stopImmediatePropagation();window.hold=null;
            window.deliver=()=>{this.dispatchEvent(new MessageEvent('message',{data:d}));delete window.deliver;};
          }
        });
      }
    };
  });
  await open('&new');await click(button('Box'));
  await fill('dim-height','5');await press('part-apply');
  await loc('#reading-height [role=alert]').waitFor();
  assert.equal(await loc('#dim-height').inputValue(),'5');
  assert.equal(await loc('#dim-height').getAttribute('aria-invalid'),'true');
  assert.equal((await engine()).revision,0);
  assert.equal((await engine()).can_export,false);
  assert.equal(await loc('#export:enabled').count(),0);
  for(const key of ['revision','undo','redo'])
    assert.equal(await loc('.inputs').getAttribute('data-'+key),'0');
  await press('part-cancel');
  await make('Box',{width:'10mm',depth:'10mm',height:'10mm'});
  assert(Math.abs((await engine()).manifest.parts[0].volume_mm3-1000)<.001);
  for(const key of ['revision','undo','redo'])
    assert.equal(await loc('.inputs').getAttribute('data-'+key),'0');
  await make('Translate',{x:'5mm'});
  await operation('Intersection');await choose('port-1','f1');await apply();
  assert(Math.abs((await engine()).manifest.parts[0].volume_mm3-500)<.001);
  await press('row-f2');await click(button('Rewire and delete…'));
  assert(await loc('#part-apply').isDisabled());
  assert.deepEqual(await loc('#replacement option').evaluateAll(options=>options.map(o=>o.value)),['','f1']);
  await choose('replacement','f1');await press('part-apply');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main').dataset.engine).diagnostics?.[0]?.code==='build.kernel');
  assert(await loc('#export').isDisabled());
  await press('part-undo');await ready();
  assert.equal((await engine()).manifest.configuration.parameters.history.length,3);
  await press('row-f1');await make('Translate',{x:'2mm'});
  await press('row-f2');await click(button('Rewire and delete…'));
  await choose('replacement','f4');await apply();
  assert(Math.abs((await engine()).manifest.parts[0].volume_mm3-800)<.001);
  await press('part-undo');await ready();
  await press('row-f3');await choose('port-0','f4');await apply();
  await press('part-undo');await ready();
  await press('row-f1');await click(button('Set output'));await ready();
  await make('Rectangular pattern',{pitch_x:'30mm',pitch_y:'20mm'});
  await press('row-f1');await click(button('Subtract'));await choose('cutter','Cylinder');
  await loc('#repeat').check();await press('part-cancel');await ready();
  assert.equal((await engine()).manifest.configuration.parameters.history.length,5);
  await fixture('common');await saveLocal();
  await press('row-a');await press('detach-width');
  await fill('dim-width','1mm / 0');await fill('dim-height','12mm');
  await press('part-apply');await loc('[role=alert]').first().waitFor();
  assert.equal(await loc('.inputs').getAttribute('data-revision'),'0');
  await press('part-cancel');await ready();
  await press('row-a');await fill('dim-width','11mm');await press('part-apply');
  await p.getByText(/uses shared/).waitFor();
  await press('detach-width');await apply();
  let doc=(await engine()).manifest.configuration.parameters;
  assert.equal(doc.parameters.length,4);assert.equal(doc.history[0].op.box.depth,'side');
  await fill('dim-width','12mm');await apply();
  doc=(await engine()).manifest.configuration.parameters;assert.equal(doc.parameters.length,4);
  await fill('dim-width','side');await apply();
  assert.equal((await engine()).manifest.configuration.parameters.history[0].op.box.width,'side');
  await press('row-shift');await fill('part-text','shift + 1mm');await press('part-apply');
  await loc('text=/cycle/').first().waitFor();await press('part-cancel');
  await fill('part-text','20');await press('part-apply');await loc('[role=alert]').first().waitFor();await press('part-cancel');
  await saved();
  await p.evaluate(()=>{window.abortNext=true;});
  await formula('shift','6mm');
  await p.waitForFunction(()=>document.querySelector('#save-status').textContent.includes('unsaved'));
  await press('projects');await download('backup','rescue.cadproject.json');await saved();
  const rescue=JSON.parse(fs.readFileSync(root+'/rescue.cadproject.json'));
  assert.equal(rescue.documents[0].design.parameters.parameters[2].expr.literal.value,6);
  await click(button('Duplicate document'));await saved();await press('close-projects');await ready();
  assert.equal(await loc('.inputs').getAttribute('data-revision'),'0');
  await download('save','before-export.json');
  assert.match(await loc('#workspace-feedback').innerText(),/solid-part\.json$/);
  let downloads=0;
  p.on('download',()=>downloads++);
  await p.evaluate(()=>{window.hold='artifact';});
  await press('export');await p.waitForFunction(()=>!!window.deliver);
  assert.equal(await loc('#workspace-feedback').count(),0);
  await press('row-shift');await fill('part-text','width /');
  assert(await loc('header').evaluate(el=>el.inert));
  await p.evaluate(()=>window.deliver());await press('part-cancel');await ready();
  assert.equal(downloads,0);
  assert.equal(await loc('#workspace-feedback').count(),0);
  await p.evaluate(()=>{window.hold='preview';});
  await press('projects');await loc('[data-document]').first().click();
  await p.waitForFunction(()=>!!window.deliver);
  assert.equal((await engine()).accepted,null);
  await loc('[data-document]').last().click();await loc('[data-document]').first().click();
  assert.equal((await engine()).accepted,null);
  await p.evaluate(()=>window.deliver());await ready();await saved();await press('close-projects');
  await p.evaluate(()=>{window.trapNext=true;});
  await press('row-shift');await fill('part-text','5mm');await press('part-apply');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main').dataset.engine).failure==='Trap');
  await press('restart');await ready();await saved();
  await p.evaluate(()=>{window.hold='preview';});
  await press('row-shift');await fill('part-text','6mm');await press('part-apply');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main').dataset.engine).failure==='Timeout',null,{timeout:22000});
  await press('restart');await ready();await saved();
  await p.evaluate(()=>window.deliver());
  assert.equal((await engine()).accepted,(await engine()).revision);
  assert.equal(downloads,0);
  const recovered=(await engine()).accepted;
  await p.evaluate(()=>{window.holdSave=true;});
  await formula('shift','5mm');
  await p.waitForFunction(()=>!!window.ack);
  await formula('shift','4mm');
  assert.match(await loc('#save-status').innerText(),/Saving/);
  await p.evaluate(()=>window.ack());await saved();
  await open();await saved();await ready();
  const volume=async expected=>assert(Math.abs((await engine()).manifest.parts[0].volume_mm3-expected)<.001);
  await volume(600);
  const stale=p;
  p=undefined;await open();await saved();await ready();await formula('shift','3mm');await saved();
  const winner=p;
  p=stale;
  await formula('shift','5mm');
  await p.waitForFunction(()=>document.querySelector('#save-status').textContent.includes('Conflict'));
  await press('projects');await click(button('Save as copy'));await saved();await ready();
  await volume(500);
  await press('close-projects');await press('new-part');await make('Cylinder',{diameter:'8mm'});
  await saved();await volume(80*Math.PI);
  await p.evaluate(()=>{window.hold='preview';});
  await press('row-p1');await fill('part-text','10mm');await press('part-apply');
  await p.waitForFunction(()=>!!window.deliver);await saved();
  await press('projects');
  await click(button('Open New project · '+rescue.id.slice(-6)));
  await loc('#row-shift').waitFor();
  assert.equal((await engine()).accepted,null);
  await p.evaluate(()=>window.deliver());await ready();await saved();await volume(700);
  await winner.close();
  write('faults.json',{abortedSave:'rescued and retried',draftDownloads:downloads,lateSwitch:'discarded',trap:'synthetic',timeout:'withheld preview, real watchdog',recovered,
    delayedAckVolume:600,conflictCopyVolume:500,projectSwitchVolume:700,
    controls:['invalid first','intersection','replace and delete','rewire','output','pattern','cancel cutter','shared definition','detach','rebind','cycle','unit']});
}
try{
  if(mode==='slice')await slice();
  else if(mode==='adapter')await adapter();
  else if(mode==='rack')await (await import('./rack645.mjs')).run({
    open,make,cut,operation,press,click,button,choose,fill,apply,loc,dimensions,action,formula,
    ready,shot,reopen,engine,write,download,saved,backup,saveLocal,log,root,page:()=>p
  });
  else if(mode==='profiles')await profiles();
  else if(mode==='plate')await plate();
  else if(mode==='other')await other();
  else if(['wide','narrow'].includes(mode))await handoff();
  else if(mode==='faults')await faults();
  else throw Error(mode);
  if(tour){await recordPage();write('tour.json',pages);}
  assert.deepEqual(pageErrors,[]);
  console.log(mode,browser.version(),'passed');
}catch(e){
  console.error((await loc('body').innerText()).slice(0,1500));
  await p.screenshot({path:root+'/error.png'});
  throw e;
}finally{await browser.close();server.close();}
