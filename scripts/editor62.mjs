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
let p;
let narrow=false;
const loc=s=>p.locator(s);
const button=name=>p.getByRole('button',{name,exact:true});
let keyboard=false;
const click=async l=>keyboard?l.press('Enter'):l.click();
const press=id=>click(loc('#'+id));
async function fill(id,x){
  const l=loc('#'+id);
  if(!keyboard)return l.fill(String(x));
  await l.press('Control+a');await l.pressSequentially(String(x));
}
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const ready=()=>p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
async function open(route=''){
  await p?.close();
  p=await context.newPage();
  if(narrow)await p.setViewportSize({width:390,height:844});
  p.on('dialog',d=>d.accept(d.defaultValue()));
  p.on('pageerror',e=>console.error(e.message.slice(0,200)));
  p.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,200));});
  p.setDefaultTimeout(7500);
  await p.goto(server.root+'/studio/?parts&debug'+route);
  await loc('#projects').waitFor();
}
async function download(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download'),press(id)]);
  await dl.saveAs(root+'/'+file);
}
async function saveLocal(){
  await press('projects');
  await click(button('New local project'));
  await saved();
  await press('close-projects');
  await ready();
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
  await click(button(kind));
  await dimensions(fields);
  await apply(name);
}
async function files(name){
  await choose('target','root');
  for(const ext of ['step','stl','3mf']){
    await choose('format',ext);
    await download('export',name+'.'+ext);
    await ready();
  }
}
const log=[];
const write=(file,data)=>fs.writeFileSync(root+'/'+file,JSON.stringify(data,null,2));
async function capture(name,failure=false){
  const e=await engine();
  const data=await loc('.inputs').evaluate(el=>({...el.dataset}));
  const command=data.command?JSON.parse(data.command):null;
  assert.equal(Number(data.revision),command?command.expected_revision+1:0);
  let design=e.manifest?.configuration;
  if(failure){
    assert(!e.can_export);
    await download('save',name+'.json');
    design=JSON.parse(fs.readFileSync(root+'/'+name+'.json'));
  }else{
    assert(e.can_export);
    assert.equal(e.manifest.parts.length,1);
    assert.equal(e.manifest.parts[0].id,'root');
    assert.equal(e.accepted,e.revision);
    write(name+'.json',design);
    await files(name);
  }
  log.push({name,command,volume:failure?null:e.manifest.parts[0].volume_mm3,
    error:failure?e.diagnostics[0].code:null,frames:await loc('[data-frame]:not(section)').allTextContents()});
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
  await click(button(label));await ready();await capture(name);
}
async function shot(name){
  await p.waitForFunction(()=>!document.querySelector('section[data-frame]')||
    JSON.parse(document.querySelector('section[data-frame]').dataset.frame||'{}')?.revision===JSON.parse(document.querySelector('main').dataset.engine).accepted);
  await p.screenshot({path:root+'/'+name+'.png',fullPage:true});
}
async function choose(id,value){
  if(!keyboard)return loc('#'+id).selectOption(value);
  const l=loc('#'+id);
  const index=await l.evaluate((el,v)=>[...el.options].findIndex(o=>o.value===v),value);
  assert(index>=0);
  await l.press('Home');
  for(let i=0;i<index;i++)await l.press('ArrowDown');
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
  await formula('p1','100mm','review');
  await press('prepare');await button('Review and reconcile').waitFor();
  assert(await loc('#export-plate').isDisabled());
  await click(button('Review and reconcile'));
  assert(await loc('#export-plate').isDisabled());
  await click(button('← Design'));
  await action('Undo','revert');
  await press('prepare');await button('Review and reconcile').waitFor();
  assert(await loc('#export-plate').isDisabled());
  await click(button('Review and reconcile'));
  await press('arrange');await download('export-plate','reviewed.3mf');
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
  await saveLocal();await open();await saved();await ready();await capture(name);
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
  await click(button('Translate'));await dimensions({x:'width / 2',y:'depth / 2'});
  await loc('#publish').check();await apply('foot');
  await make('Box',{width:'height',depth:'depth',height:'40mm'},'upright');
  await make('Translate',{x:'height / 2',y:'depth / 2'},'web');
  await click(button('Union'));await choose('port-0','f2');await choose('port-1','f4');await apply('joined');
  await make('Cylinder',{diameter:'5mm',height:'height + 2mm'},'drill');
  await make('Translate',{x:'45mm',y:'20mm',z:'-1mm'},'vertical');
  await press('row-f6');await click(button('Rotate'));await choose('axis','Y');await apply('turned');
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
async function commonFail(name){
  await press('row-shift');await fill('part-text','20mm');await press('part-apply');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main').dataset.engine).diagnostics?.[0]?.code==='build.empty');
  const e=await engine();assert.match(e.diagnostics[0].message,/overlap/);
  assert(await loc('#export').isDisabled());assert(await loc('#prepare').isDisabled());
  await capture(name,true);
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
  await loc('#part-text').press('Tab');await shot('shared');
  await loc('#part-text').press('Enter');await ready();
  await capture('keyWide');
  assert.deepEqual(log.at(-1).command,{expected_revision:0,action:{batch:{edits:[{formula:{id:'width',text:'120mm'}}]}}});
  assert.match(await loc('.output').innerText(),/array, blank, first, holes, px, width, x/);
  await press('row-tool');await click(button('Delete'));
  await p.getByText(/ref.missing/).first().waitFor();
  assert.equal(await loc('.inputs').getAttribute('data-revision'),'1');
  await press('row-holes');await action('Suppress','keySuppressed');assert.equal(log.at(-1).frames.length,0);
  await action('Restore','keyRestore');assert.equal(log.at(-1).frames.length,4);
  await press('row-tool');await click(button('Move up'));await ready();
  await p.waitForFunction(()=>document.activeElement.id==='row-tool');
  assert.equal(await loc('.part-row').first().getAttribute('id'),'row-tool');
  await capture('keyReorder');
  await saveLocal();await press('prepare');await press('arrange');await press('save-plan');await saved();
  await click(button('← Design'));
  await formula('width','100mm','review');
  await action('Undo','keyUndo');
  await press('prepare');await button('Review and reconcile').waitFor();
  assert(await loc('#export-plate').isDisabled());
  await click(button('← Design'));
  await fixture('common');await saveLocal();await capture('common');
  await commonFail('empty');assert.match((await engine()).status,/last valid/);await shot('failure');
  await action('Undo','commonUndo');
  await commonFail('again');await saved();await press('projects');await download('backup','failed.cadproject.json');
  await open();await saved();
  await p.waitForFunction(()=>JSON.parse(document.querySelector('main').dataset.engine).diagnostics?.[0]?.code==='build.empty');
  assert(await loc('#part-undo').isDisabled());
  await capture('failedOpen',true);
  await formula('shift','5mm','commonRepair');await shot('recovery');
  await press('restart');await ready();await saved();
  assert.equal((await engine()).manifest.parts[0].volume_mm3,500);
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
}
try{
  if(mode==='slice')await slice();
  else if(mode==='plate')await plate();
  else if(mode==='other')await other();
  else if(['wide','narrow'].includes(mode))await handoff();
  else throw Error(mode);
  console.log(mode,browser.version(),'passed');
}catch(e){
  console.error((await loc('body').innerText()).slice(0,1500));
  await p.screenshot({path:root+'/error.png'});
  throw e;
}finally{await browser.close();server.close();}
