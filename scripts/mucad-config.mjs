// Configuration acceptance for the private µcad browser example.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {restore} from './mucad-frame.mjs';
import {pin,paused,clearPin,comparison,compareFile,restorePin} from './mucad-compare.mjs';
import {availability,step} from './mucad-history.mjs';
import {overlay,overlayPath} from './mucad-overlay.mjs';
import {saveVariation,pinVariation,applyVariation,emptyVariations} from './mucad-variations.mjs';

const filename=id=>`${id}.mucad-config.json`;
const file=(dir,id)=>`${dir}/${filename(id)}`;
const bytes=data=>({name:'input.json',mimeType:'application/json',
  buffer:Buffer.isBuffer(data)?data:Buffer.from(typeof data==='string'?data:JSON.stringify(data))});

export async function downloadConfig(page,dir,id,values){
  const [result]=await Promise.all([
    page.waitForEvent('download'),page.getByRole('button',{name:'Download JSON'}).click(),
  ]);
  assert.equal(result.suggestedFilename(),filename(id));
  await result.saveAs(file(dir,id));
  const saved=JSON.parse(await readFile(file(dir,id),'utf8'));
  const {descriptor,definition}=await page.evaluate(id=>window.microcadCatalog.find(e=>e.descriptor.identity.id===id),id);
  assert.match(definition,/^[0-9a-f]{64}$/);
  assert.deepEqual(saved,{kind:'mucad-config',version:1,identity:descriptor.identity,definition,values});
}

async function rejected(page,input){
  // The reader remounts the input after each selection, including repeats.
  const previous=await page.locator('#open-config').elementHandle();
  await previous.setInputFiles(input);
  await page.waitForFunction(el=>!el.isConnected,previous);
  const message=page.locator('#config-message').filter({hasNotText:'Checking configuration'});
  await message.waitFor();
  return message.innerText();
}

export async function checkConfigs(page,dir,sample){
  const plate=file(dir,'mount'),spacer=file(dir,'spacer');
  const original=JSON.parse(await readFile(plate,'utf8'));
  const standoff=JSON.parse(await readFile(file(dir,'standoff'),'utf8'));
  const typed=edits=>({...standoff,values:{...standoff.values,...edits}});
  const socket=JSON.parse(await readFile(file(dir,'socket'),'utf8'));
  const choice=profile=>({...socket,values:{...socket.values,profile}});
  const guide=JSON.parse(await readFile(file(dir,'guide'),'utf8'));
  const single=pitch=>({...guide,values:{...guide.values,pitch}});
  const slot=JSON.parse(await readFile(file(dir,'slot'),'utf8'));
  const rotated=angle=>({...slot,values:{...slot.values,angle}});
  const tube=JSON.parse(await readFile(file(dir,'tube'),'utf8'));
  const frame=JSON.parse(await readFile(file(dir,'frame'),'utf8'));
  const tray=JSON.parse(await readFile(file(dir,'tray'),'utf8'));
  const bin=JSON.parse(await readFile(file(dir,'bin'),'utf8'));
  const width=page.locator('input[name="/width"]');
  const open=input=>page.setInputFiles('#open-config',input);
  const edit=w=>({...original,values:{...original.values,width:w}});
  const jobs=()=>page.evaluate(()=>window.jobs.length);
  const report={rejected:[]};
  await pin(page);
  await width.fill('-');
  await page.locator('#stale-preview').waitFor();
  const before=await jobs();
  const wire=JSON.stringify(original);
  for(const [name,data] of [
    ['future',{...original,version:2}],['kind',{...original,kind:'cad-template'}],
    ['extra',{...original,source:'Mount();'}],['identity',{...original,identity:{...original.identity,revision:'future'}}],
    ['unknown',{...original,values:{...original.values,hidden:5}}],
    ['missing',{...original,values:{width:100}}],
    ['duplicate',wire.replace('"width":','"w\\u0069dth":80,"width":')],
    ['invalid encoding',Buffer.from([0xff])],['oversize',Buffer.alloc(8193,32)],
    ['type',edit('100')],['range',edit(201)],
    ['fractional count',typed({sides:5.5})],['out-of-range count',typed({sides:13})],
    ['string count',typed({sides:'5'})],['string boolean',typed({drilled:'false'})],
    ['numeric boolean',typed({drilled:0})],
    ['unknown choice',choice('Triangle')],['wrong case',choice('square')],
    ['numeric choice',choice(1)],['choice array',choice(['Square'])],
    ['missing hidden spacing',single(undefined)],['invalid hidden spacing',single(81)],
    ['wrong hidden type',single('32')],
    ['angle with unit',rotated('-45°')],['negative angle outside range',rotated(-91)],
    ['derived override',{...tube,values:{...tube.values,inner:12}}],
    ['derived instead of wall',{...tube,values:{outer:20,inner:12,length:40}}],
    ['intermediate override',{...frame,values:{...frame.values,recess:44}}],
    ['chained override',{...frame,values:{outer:60,rim:8,opening:30}}],
    ['area override',{...tray,values:{...tray.values,floor_area:600}}],
    ['area instead of depth',{...tray,values:{width:80,wall:3,floor_area:3256}}],
    ['capacity override',{...bin,values:{...bin.values,capacity:10000}}],
    ['capacity instead of height',{...bin,values:{side:56,wall:3,capacity:100000}}],
  ]){
    const message=await rejected(page,bytes(data));
    assert.equal(await width.inputValue(),'-');
    assert.equal(await page.locator('#volume').textContent(),'23698.89 mm³');
    report.rejected.push({name,message});
  }
  assert.equal(await jobs(),before);
  for(const [name,w,expected] of [['clearance',12,/leave material/],['bad mesh',111,/preview failed/]]){
    const message=await rejected(page,bytes(edit(w)));
    assert.match(message,expected);
    assert.equal(await width.inputValue(),'-');
    report.rejected.push({name,message});
  }
  // The user can decline even a valid replacement without losing raw text.
  const decide=async (accept,expected=/current edits/)=>{
    const dialog=page.waitForEvent('dialog');
    const opening=open(spacer);
    const confirm=await dialog;
    assert.equal(confirm.type(),'confirm');
    assert.match(confirm.message(),expected);
    if(accept)await confirm.accept();else await confirm.dismiss();
    await opening;
  };
  await decide(false);
  await page.locator('#config-message').waitFor({state:'detached'});
  assert.equal(await width.inputValue(),'-');
  await paused(page);
  const start=await jobs();
  await decide(true);
  await page.locator('main[data-current="true"] [data-model="spacer"]').waitFor();
  await emptyVariations(page);
  assert.equal(await page.getByRole('button',{name:'Clear pin'}).count(),0);
  assert.equal(await page.locator('input[name="/bore"]').inputValue(),'22');
  assert.equal(await page.locator('#volume').textContent(),'1155.99 mm³');
  assert.equal(await jobs(),start+1);
  await open(plate);
  await width.waitFor();
  await sample(100.125,50,6,8,0);
  await availability(page,false,false);
  const held=async ()=>{
    await open(bytes(edit(110)));
    await page.waitForFunction(()=>window.release);
  };
  const release=()=>page.evaluate(async ()=>{
    window.release();delete window.release;
    await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())));
  });
  // An old success must not supersede a newer file selection, even if the
  // second file failed to open and the old editor is still mounted.
  await held();
  const error=await rejected(page,bytes({}));
  await release();
  assert.equal(await page.locator('#config-message').innerText(),error);
  assert.equal(await width.inputValue(),'100.125');
  // A later edit also invalidates an already evaluated opening.
  await held();
  await width.fill('90');
  await sample(90);
  await release();
  assert.equal(await width.inputValue(),'90');
  const edited=Number(await page.locator('main').getAttribute('data-revision'));
  await held();
  await step(page,'Undo',1);
  await release();
  assert.equal(await width.inputValue(),'100.125');
  await step(page,'Redo',edited);
  assert.equal(await width.inputValue(),'90');
  // Restoring while a candidate file is in flight also supersedes it.
  // The recovered width still differs from the opening configuration.
  await width.fill('-');
  await page.locator('#stale-preview').waitFor();
  await held();
  report.recovered=await restore(page);
  await release();
  assert.equal(await width.inputValue(),'90');
  await decide(false);
  await page.locator('#config-message').waitFor({state:'detached'});
  assert.equal(await width.inputValue(),'90');
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  await sample(80);
  assert.equal(await width.inputValue(),'80');
  const reset=Number(await page.locator('main').getAttribute('data-revision'));
  assert.equal(await page.locator('#config-message').count(),0);
  // Compare a real download against an edited plate, superseding a pending
  // opening. Even an identical model ID needs the exact definition.
  await held();
  const compareStart=await jobs();
  await compareFile(page,plate);
  await release();
  assert.equal(await page.locator('#config-message').count(),0);
  const saved=await comparison(page);
  assert.deepEqual(saved.changes,[['Plate width','100.125 mm → 80 mm']]);
  assert.deepEqual(saved.measures.at(-1),['Volume (mm³)','29736.39','-6037.50']);
  await page.screenshot({path:`${dir}/compare-file.png`});
  await overlay(page,true);
  const fileOutline=await overlayPath(page);
  await compareFile(page,plate);
  await compareFile(page,spacer,/different model or revision/);
  await compareFile(page,bytes({...original,definition:'0'.repeat(64)}),/different model or revision/);
  await compareFile(page,bytes(edit('80')),/must be a number/);
  await compareFile(page,bytes(edit(201)),/outside the allowed range/);
  assert.equal(await jobs(),compareStart+2);
  await compareFile(page,bytes(edit(12)),/leave material/);
  await compareFile(page,bytes(edit(111)),/preview failed/);
  assert.equal(await overlayPath(page),fileOutline);
  assert.deepEqual(await comparison(page),saved);
  assert.equal(await page.locator('#pinned-file').textContent(),filename('mount'));
  // A delayed comparison cannot replace a newer file, a manual pin or a
  // cleared pin. History navigation also invalidates it.
  const holdComparison=async ()=>{
    await page.setInputFiles('#compare-config',bytes(edit(110)));
    await page.waitForFunction(()=>window.release);
    await page.locator('#compare-message').filter({hasText:'Checking comparison'}).waitFor();
  };
  await holdComparison();
  await compareFile(page,plate);
  await release();
  assert.deepEqual(await comparison(page),saved);
  await holdComparison();
  await rejected(page,bytes({}));
  await release();
  assert.deepEqual(await comparison(page),saved);
  await holdComparison();
  await step(page,'Undo',edited);
  await release();
  assert.deepEqual((await comparison(page)).changes,[['Plate width','100.125 mm → 90 mm']]);
  await step(page,'Redo',reset);
  assert.deepEqual(await comparison(page),saved);
  await holdComparison();
  await width.fill('-');
  await page.locator('#stale-preview').waitFor();
  await release();
  assert.equal(await width.inputValue(),'-');
  await restore(page);
  assert.deepEqual(await comparison(page),saved);
  // Restore the last checked file even while another comparison is in flight.
  await holdComparison();
  const pinned=await restorePin(page);
  await release();
  assert.equal(await width.inputValue(),'100.125');
  assert.equal(await page.locator('#pinned-file').textContent(),filename('mount'));
  await step(page,'Undo',reset);
  assert.deepEqual(await comparison(page),saved);
  await held();
  assert.equal(await restorePin(page),pinned);
  await release();
  assert.equal(await width.inputValue(),'100.125');
  await step(page,'Undo',reset);
  // Undoing the restoration returns to unsaved edits. Declining a file
  // replacement preserves both the pin and the redo step.
  await decide(false);
  await page.locator('#config-message').waitFor({state:'detached'});
  await availability(page,true,true);
  assert.deepEqual(await comparison(page),saved);
  await holdComparison();
  await pin(page,true);
  await release();
  assert.notEqual(await overlayPath(page),fileOutline);
  assert.equal(await page.locator('#pinned-file,#compare-message').count(),0);
  assert.deepEqual((await comparison(page)).changes,[]);
  await holdComparison();
  await clearPin(page);
  await release();
  assert.equal(await page.locator('#pinned-file,#compare-message,table').count(),0);
  await step(page,'Undo',edited);
  report.middle=await saveVariation(page,'Middle');
  await step(page,'Redo',reset);
  await decide(false,/named variations/);
  await page.locator('#config-message').waitFor({state:'detached'});
  await holdComparison();
  await pinVariation(page,'Middle');
  await release();
  assert.deepEqual((await comparison(page)).changes,[['Plate width','90 mm → 80 mm']]);
  await held();
  await applyVariation(page,'Middle',edited);
  await release();
  assert.equal(await width.inputValue(),'90');
  await step(page,'Undo',reset);
  await clearPin(page);
  report.compared=saved;
  report.restored=['spacer','mount'];
  report.supersededBy=['file','edit','undo','restore','comparison','restore pin','variation'];
  return report;
}

// A clean profile can use the file. Reusing the identity after changing
// the source in a second profile must not silently change its meaning.
export async function changedCatalog(browser,url,dir){
  for(const changed of [false,true]){
    const page=await browser.newPage();
    try {
      if(changed)await page.route('**/catalog.mjs',async route=>{
        const response=await route.fetch();
        const source=await response.text();
        const body=source.replace('width - 12mm','width - 13mm');
        assert.notEqual(source,body);
        await route.fulfill({response,body});
      });
      await page.goto(url);
      await page.locator('main[data-current="true"] canvas').waitFor();
      await page.context().setOffline(true);
      const plate=file(dir,'mount');
      if(changed){
        await compareFile(page,plate,/different model or revision/);
        assert.equal(await page.locator('#pinned-file').count(),0);
        assert.match(await rejected(page,plate),/different model or revision/);
        assert.equal(await page.locator('input[name="/width"]').inputValue(),'80');
      }else{
        await page.setInputFiles('#open-config',plate);
        await page.locator('#volume').filter({hasText:'29736.39'}).waitFor();
        assert.equal(await page.locator('input[name="/width"]').inputValue(),'100.125');
      }
    } finally {await page.close();}
  }
}
