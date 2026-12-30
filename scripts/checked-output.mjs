// Browser checks for the handoff from approved inputs to a saved or exported job.
import assert from 'node:assert/strict';
import {mkdir,readFile} from 'node:fs/promises';
import {chromium} from 'playwright';
import {args,serve} from './browser05.mjs';

const out=process.argv[2]||'target/checked-output';
await mkdir(out,{recursive:true});
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const errors=[];
const cases={
  async touch({p,ctx,go,ready,click,shot}){
    const cdp=await ctx.newCDPSession(p);
    const visible=selector=>p.locator(selector).evaluate(el=>{
      const r=el.getBoundingClientRect();
      return [r.top+2,r.bottom-2].every(y=>el.contains(document.elementFromPoint(r.x+r.width/2,y)));
    });
    for(const viewport of [{width:360,height:640},{width:390,height:844}]){
      await p.setViewportSize(viewport);
      await go('/cad-studio/?parts');await ready();
      await p.tap('.jump-operations');await p.waitForSelector('#find-operation:focus');
      for(const id of ['#find-operation','#new-sketch','#add-hole'])assert(await visible(id),id);
      await shot(`palette-${viewport.width}`);
      await p.tap('#add-hole');await p.waitForSelector('.trial-status');
      const slider=p.locator('.panel-splitter');
      const r=await slider.boundingBox();assert(r.height>=44);
      const before=(await p.locator('article').boundingBox()).height;
      const point={x:r.x+r.width/2,y:r.y+r.height/2};
      const send=(type,dy)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:dy===undefined?[]:[{...point,y:point.y+dy}]});
      await send('touchStart',0);await send('touchMove',100);await send('touchEnd');
      await p.waitForFunction(h=>document.querySelector('article').getBoundingClientRect().height>h+85,before);
      const box=await p.locator('.cad-viewport').first().boundingBox();
      const badge=await p.locator('.trial-status').boundingBox();
      assert(box.y+box.height<=badge.y+1 && box.height>180,JSON.stringify({box,badge}));
      await shot(`touch-${viewport.width}`);
      await p.getByRole('button',{name:'Go to Apply'}).tap();await p.waitForSelector('#review-edit:focus');
      await p.waitForFunction(()=>document.querySelector('article').getBoundingClientRect().height<=innerHeight*.36);
      assert(await visible('#part-cancel'));assert(await visible('#hole-accept'));
      await shot(`apply-${viewport.width}`);
      await p.tap('#part-cancel');await ready();
      await go('/customizer/?model=enclosure');await ready();await p.tap('#hardware-inputs summary');
      for(const [key,v] of Object.entries({width:95,depth:32,height:20}))await p.fill(`#hardware-${key}`,String(v));
      await click('Review dimensions');await p.waitForSelector('[name="/width"]:focus');
      assert(await visible('[name="/width"]'));
      const field=await p.locator('[name="/width"]').boundingBox();
      const warning=await p.locator('.fit-summary').boundingBox();
      assert(field.y-warning.y-warning.height>=24,'Leave room for the Width label');
      await shot(`width-${viewport.width}`);
    }
  },
  async quantities({p,go,ready,saved,click,file,shot}){
    await go('/customizer/?model=washer');await ready();
    await p.click('#prepare');await p.fill('#quantity','6');await click('Set quantity');
    await p.click('#arrange');await p.click('#save-plan');
    await p.waitForSelector('.prepare-tools:has-text("Plan saved locally")');
    await click('← Design');await ready();
    await p.fill('[name="/bore"]','7.4');await p.press('[name="/bore"]','Tab');await ready();await saved();
    await p.click('#projects');await p.click('#duplicate-quantities');await saved();await ready();
    await file('#backup','six.json');await p.click('#close-projects');
    await p.waitForSelector('.manufacture:has-text("Quantities saved")');
    await p.click('#prepare');await p.waitForSelector('#copy-review');
    await click('Review and reconcile');await p.waitForSelector('.placement-status:has-text("0 of 6")');
    await p.click('#arrange');
    await p.keyboard.press('Tab');await p.waitForSelector('.skip-download:focus');
    await p.keyboard.press('Enter');await p.waitForSelector('#export-plate:focus');
    assert.equal(await p.locator('#workspace .btn-primary:visible').count(),1);
    await file('#export-plate','six.3mf');
    await p.waitForSelector('.download-receipt:has-text("6 pieces")');await shot('six-placed');
  },
  async repair({p,go,ready,click,file,shot}){
    await go('/customizer/?model=enclosure');await ready();
    await p.click('#hardware-inputs summary');
    await p.fill('#hardware-width','105');await p.fill('#hardware-depth','60');
    await p.click('#prepare');await p.click('#arrange');await p.click('#save-plan');
    await p.waitForSelector('.placement-status:has-text("Plan not saved")');
    await p.locator('#repair-2').fill('20');await p.click('#save-plan');
    await p.waitForSelector('.prepare-tools:has-text("Plan saved locally")');
    await click('← Design');await p.reload();await p.waitForSelector('#switch-document');await ready();
    assert.match(await p.innerText('.manufacture'),/side wall/);
    await p.click('#hardware-inputs summary');await p.fill('#hardware-height','');
    await p.click('#prepare');await click('Private backup');
    await p.waitForSelector('#workspace .download-receipt:has-text("Backup paused")');await shot('backup-paused');
    await p.locator('#repair-2').pressSequentially('21');
    await file('button:text-is("Private backup")','repaired.json');
    assert.deepEqual(JSON.parse(await readFile(`${out}/repaired.json`)).documents[0].hardware_mm,[105,60,21]);
    assert.match(await p.innerText('#export-plate'),/test prototype/);
    assert.match(await file('#export-plates','override-plates.zip'),/fit-override/);
    await click('← Design');await ready();
    assert.match(await file('#bundle','override-bundle.zip'),/fit-override/);
    await ready();await file('#save','public-design.json');
    assert(!JSON.stringify(JSON.parse(await readFile(`${out}/public-design.json`))).includes('hardware_mm'));
  },
  async parked({p,go,ready,project,saved,file,shot}){
    await go('/customizer/?model=enclosure');await ready();await project();
    await go('/customizer/?model=enclosure');await ready();await p.click('#hardware-inputs summary');
    for(const [key,v] of Object.entries({width:95,depth:32,height:20}))await p.fill(`#hardware-${key}`,String(v));
    await p.click('#projects');await p.getByRole('button',{name:/Open New project/}).click();await saved();await ready();
    if(!await p.isVisible('#close-projects'))await p.click('#projects');
    await p.waitForSelector('#recover-enclosure');await shot('recover-hardware');
    await file('#backup','before-recovery.json');
    assert(!JSON.parse(await readFile(`${out}/before-recovery.json`)).documents[0].hardware_mm);
    await p.fill('#parked-2','');await p.click('#recover-enclosure');
    await p.waitForSelector('#library:has-text("Complete all three measurements")');
    assert.equal(await p.locator('#switch-document option').count(),1);
    await p.fill('#parked-2','20');
    await p.click('#recover-enclosure');await ready();await saved();
    assert.equal(await p.inputValue('#hardware-width'),'95');
    assert.match(await file('#export','recovered.step'),/fit-override/);
  },
  async copiedSource({p,ctx,go,ready,saved,click}){
    await go('/customizer/?model=enclosure');await ready();await p.click('#hardware-inputs summary');
    for(const [key,v] of Object.entries({width:60,depth:32,height:20}))await p.fill(`#hardware-${key}`,String(v));
    await p.click('#prepare');await p.click('#arrange');await p.click('#save-plan');
    await p.waitForSelector('.prepare-tools:has-text("Plan saved locally")');await click('← Design');
    const b=await ctx.newPage();await b.goto(server.root+'/cad-studio/');
    await b.waitForSelector('#copy-document');await b.waitForSelector('#prepare:enabled');
    await p.bringToFront();if(!await p.isVisible('#hardware-width'))await p.click('#hardware-inputs summary');
    await p.fill('#hardware-width','95');await click('Keep in document');await saved();
    await b.bringToFront();await b.waitForSelector('#save-status:has-text("Saved version changed")');
    const prompt=b.waitForEvent('dialog').then(async d=>{const message=d.message();await d.dismiss();assert.match(message,/60 × 32 × 20.*Open saved project/)});
    await Promise.all([prompt,b.click('#copy-document')]);
    const [tab]=await Promise.all([b.waitForEvent('popup'),b.getByRole('button',{name:/Open saved project in/}).click()]);
    await tab.waitForSelector('#prepare:enabled');assert.equal(await tab.inputValue('#hardware-width'),'95');
  },
  async face({p,go,ready,file,shot}){
    await p.setViewportSize({width:1280,height:720});await go('/cad-studio/?parts&new');
    for(const id of ['new-sketch','draw-rectangle','draw-add','draw-finish','add-extrude'])await p.click('#'+id);
    await p.waitForSelector('.proposed-stock');await shot('positive');
    await p.selectOption('#direction','negative');await p.fill('#dim-depth','25');await shot('negative');
    await p.selectOption('#direction','positive');await p.fill('#dim-depth','6');
    await p.click('#part-apply');await ready();
    for(const label of ['Box','Rounded box','Cylinder','Obround','Stepped','Tapered','Translate','Rotate','Mirror','Rectangular pattern','Union','Subtract','Intersection','Add parameter','Parameter table','Extrude','Revolve','Pocket','Additive','Fillet and chamfer','New sketch','Drill hole']){
      await p.fill('#find-operation',label);
      await p.locator('.operation-palette').getByRole('button',{name:label,exact:true}).waitFor();
    }
    await p.click('#add-hole');await p.waitForSelector('.trial-status');
    assert(await p.isDisabled('#part-apply'));assert(await p.isDisabled('#export'));
    assert.equal(parseFloat(await p.inputValue('#dim-x')),10);assert.equal(parseFloat(await p.inputValue('#dim-y')),5);
    await p.waitForSelector('.hole-plan');await shot('first-drill');
    await p.check('#hole-accept');await p.click('#part-apply');await ready();await file('#export','centred.step');
  },
  async scope({p,go,ready,file,shot}){
    await go('/cad-studio/?model=assembly');await ready();
    await p.getByLabel('Show Left spacer',{exact:true}).uncheck();
    await p.waitForSelector('.manufacture:has-text("Left spacer")');
    await file('#save','assembly-ids.json');
    const design=JSON.parse(await readFile(`${out}/assembly-ids.json`));
    const ids=['production-mount-version-2026-fitting-plate','production-mount-version-2026-fitting-washer'];
    for(const [i,id] of ids.entries()){
      const def=design.parameters.definitions[i];
      for(const instance of design.parameters.instances)if(instance.definition===def.id)instance.definition=id;
      def.id=id;
    }
    await p.setInputFiles('#import',{name:'named.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(design))});
    await p.waitForSelector('#target:has-text("production")');await ready();
    for(const [i,id] of ids.entries()){
      await p.selectOption('#target',id);assert((await file('#export',`named-${i}.step`)).includes(id));await ready();
    }
    assert.match(await p.innerText('#bundle'),/Whole design ×3/);await shot('whole-design');
  },
  async snapshots({p,go,ready,project,saved,file,shot}){
    await go('/customizer/?model=washer');await ready();await project();
    const thin=await file('#save','thin.json');
    assert.match(thin,/^Flat-washer---r1-[a-f0-9]{8}\.json$/);
    const design=JSON.parse(await readFile(`${out}/thin.json`));design.parameters.thickness=6;
    await p.setInputFiles('#import',{name:'thick.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(design))});
    await p.waitForFunction(()=>document.querySelector('#switch-document')?.options.length===2);await ready();await saved();
    const thick=await file('#save','thick.json');
    assert.notEqual(thin,thick);
    const token=thick.slice(-13,-5);
    assert.equal(new Set(await p.locator('#switch-document option').allTextContents()).size,2);
    assert((await p.locator('#switch-document option:checked').innerText()).includes(token));
    await p.click('#create');await p.click('#create-assembly');await ready();await saved();
    assert.match(await p.innerText('#insert-0'),/2 mm thick/);
    assert.match(await p.innerText('#insert-1'),/6 mm thick/);
    assert((await p.innerText('#insert-1')).includes(token));
    await p.click('#insert-1');await p.fill('#insert-name','x'.repeat(65));await p.waitForSelector('#confirm-insert:disabled');
    await p.fill('#insert-name','Lower spacer');await p.waitForSelector('#confirm-insert:enabled');await shot('instance');
    await p.click('#confirm-insert');await ready();await saved();await file('#save','placed.json');
    assert.equal(JSON.parse(await readFile(`${out}/placed.json`)).parameters.instances.at(-1).name,'Lower spacer');
  },
  async longTitle({p,go,ready,saved,click,shot}){
    await go('/customizer/?model=washer');await ready();
    await p.keyboard.press('Control+s');
    await p.getByLabel('First document').fill('Laser enclosure standoff for left corner of main control board test fixture');
    await click('Save locally');await saved();
    await p.click('#create');await p.click('#create-assembly');await ready();await saved();
    await p.click('#insert-0');await p.waitForSelector('#confirm-insert:enabled');
    const name=await p.inputValue('#insert-name');
    assert(name.length<=64 && name.includes('2 mm thick'));
    await shot('long-title');await p.click('#confirm-insert');await ready();await saved();
  },
  async branches({ctx,p,go,ready,project,saved,file,shot}){
    await go('/customizer/?model=washer');await ready();await project();
    const b=await ctx.newPage();
    b.on('dialog',d=>d.accept());
    await b.goto(server.root+'/customizer/');await b.waitForSelector('#switch-document');await b.waitForSelector('#prepare:enabled');
    await p.bringToFront();await p.fill('[name="/bore"]','6.2');await p.press('[name="/bore"]','Tab');
    await ready();await saved();const first=await file('#export','branch-a.step');
    await b.bringToFront();await b.waitForSelector('#save-status:has-text("Saved version changed")');
    await b.fill('[name="/bore"]','7.4');await b.press('[name="/bore"]','Tab');
    await b.waitForSelector('#save-status:has-text("unsaved")');
    if(await b.isVisible('#close-projects'))await b.click('#close-projects');
    const [download]=await Promise.all([b.waitForEvent('download'),b.click('#export')]);
    await download.saveAs(`${out}/branch-b.step`);
    const second=download.suggestedFilename();
    assert.match(first,/^washer-bore6p2mm-([0-9a-f]{16})-.*-r2\.step$/);
    assert.match(second,/^washer-bore7p4mm-([0-9a-f]{16})-unverified-.*-r2\.step$/);
    assert.notEqual(first.split('-')[2],second.split('-')[2]);
    await b.click('#projects');await b.waitForSelector('#library:has-text("Autosave paused")');
    await b.close();await shot('first-branch');
  },
  async requirements({p,go,ready,click,file,dialogs,shot}){
    await go('/customizer/?model=enclosure');await ready();
    await p.getByLabel('Show Lid',{exact:true}).uncheck();
    await p.waitForSelector('.manufacture:has-text("Includes hidden parts: Lid")');
    await p.selectOption('#target','base');
    assert.match(await p.innerText('.manufacture'),/Whole design includes hidden parts: Lid/);
    await p.selectOption('#target','*');
    await p.click('#hardware-inputs summary');
    for (const [k,v] of Object.entries({width:95,depth:32,height:20}))await p.fill('#hardware-'+k,String(v));
    for(const id of ['washer','enclosure']){await p.selectOption('#model',id);await ready()}
    assert.equal(await p.inputValue('#hardware-width'),'95');
    assert.match(await file('#export','parked.step'),/fit-override/);
    if(!await p.isVisible('#hardware-height'))await p.click('#hardware-inputs summary');
    await p.fill('#hardware-height','');
    assert.match(await p.innerText('.fit-summary'),/Incomplete measurements.*touches or crosses.*side wall/);
    await p.click('#prepare');await p.click('#arrange');
    assert.match(await file('#export-plate','partial.3mf'),/fit-override/);
    await click('← Design');
    if(!await p.isVisible('#hardware-width'))await p.click('#hardware-inputs summary');
    await p.fill('#hardware-width','60');
    assert.match(await file('#export','unchecked.step'),/fit-unchecked/);
    await p.click('#prepare');await p.click('#arrange');
    await p.setViewportSize({width:360,height:640});await p.click('.prep-nav button:text-is("Export")');
    await shot('incomplete');
    assert(await p.locator('.placement-status').evaluate(el=>el.clientHeight>=el.scrollHeight-1));
    assert.match(await file('#export-plate','unchecked.3mf'),/fit-unchecked/);
    await click('← Design');await p.reload();await ready();
    assert(dialogs.includes(''));
  },
  async independent({ctx,p,go,ready,click,file,shot,saved}){
    await go('/customizer/?model=enclosure');await ready();
    await p.click('#hardware-inputs summary');
    for(const [k,v] of Object.entries({width:95,depth:32,height:20}))await p.fill('#hardware-'+k,String(v));
    await p.click('#prepare');await p.fill('#quantity','3');await click('Set quantity');
    await p.click('#arrange');await click('Fix angle');await click('Lock');await p.click('#save-plan');
    await p.waitForSelector('.prepare-tools:has-text("Plan saved locally")');
    await click('← Design');await p.click('#projects');await file('#backup','with-plan.json');
    const source=JSON.parse(await readFile(`${out}/with-plan.json`));
    const studio=await ctx.newPage();await studio.goto(server.root+'/cad-studio/');
    await studio.waitForSelector('#copy-document');await studio.waitForSelector('#prepare:enabled');
    assert(await studio.isVisible('#measure'));
    const [tab]=await Promise.all([studio.waitForEvent('popup'),studio.click('#copy-document')]);
    await tab.waitForSelector('#prepare:enabled');assert.equal(await tab.inputValue('#hardware-width'),'95');
    assert.match(await tab.innerText('.manufacture'),/side wall/);
    await tab.click('#projects');
    const [backup]=await Promise.all([tab.waitForEvent('download'),tab.click('#backup')]);
    const copy=JSON.parse(await readFile(await backup.path()));
    assert.notEqual(source.id,copy.id);assert.notEqual(source.active,copy.active);
    assert.equal(copy.documents.length,1);assert.equal(copy.documents[0].plan.copies.length,6);
    assert(source.documents[0].plan.copies.some(c=>c.locked && c.allowed!==15));
    assert(copy.documents[0].plan.copies.every(c=>c.plate==null&&!c.locked&&c.allowed===15&&c.turn===0));
    await tab.close();await studio.close();await p.bringToFront();
    await p.click('#duplicate-quantities');await saved();await ready();await p.click('#close-projects');
    await p.click('#prepare');await p.waitForSelector('#arrange');
    assert.match(await p.innerText('.placement-status'),/0 of 6 placed/);
    await click('← Design');await p.click('#projects');await p.click('#save-variant');await saved();await ready();
    await p.click('#close-projects');
    if(!await p.isVisible('#hardware-width'))await p.click('#hardware-inputs summary');
    await p.fill('#hardware-width','60');assert.match(await p.innerText('.fit-summary'),/Saved hardware hits/);
    await click('Keep in document');await saved();
    await p.click('#projects');await p.locator('[data-compare]').first().click();await shot('comparison');
    const text=await p.innerText('#comparison');
    for(const value of ['95 ×','60 ×','6 planned','no print plan'])assert(text.includes(value),text);
  },
  async pairCheck({p,go,ready,file,shot,decline}){
    await go('/cad-studio/?model=assembly');await ready();
    await file('#save','pair-source.json');
    const design=JSON.parse(await readFile(`${out}/pair-source.json`));
    const items=design.parameters.instances;
    for(let i=0;i<4;i++)items.push({...items[0],id:`extra${i}`,name:`Extra ${i}`,translation:[20+90*i,0,0]});
    await p.setInputFiles('#import',{name:'eight.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(design))});
    await p.waitForSelector(':nth-match([data-instance],8)');await ready();
    await p.click('#prepare');await p.click('#arrange');
    await p.waitForSelector('.placement-status:has-text("5876.78")');
    assert.match(await file('#export-plate','eight.3mf'),/fit-override/);
    await p.click('.prepare button:text-is("← Design")');await ready();
    items.push({...items[0],id:'extra4',name:'Extra 4',translation:[380,0,0]});
    await p.setInputFiles('#import',{name:'nine.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(design))});
    await p.waitForSelector(':nth-match([data-instance],9)');await ready();
    await file('#save','nine.json');
    await p.click('#prepare');await p.click('#arrange');await p.waitForSelector('#export-plate:enabled');
    await p.waitForSelector('.placement-status:has-text("Assembly fit unchecked")');
    decline();await p.click('#export-plate');await p.waitForSelector('.prepare:has-text("Download cancelled")');
    assert.match(await file('#export-plate','nine.3mf'),/fit-unchecked/);
    await p.click('.placement-status button:text-is("Check all assembly pairs")');
    await p.waitForSelector('.placement-status:has-text("Assembly overlap"):has-text("5876.78")');await shot('overlap');
    assert.match(await file('#export-plate','checked-nine.3mf'),/fit-override/);
    await p.click('.prepare button:text-is("← Design")');await ready();
    await p.waitForSelector('.manufacture:has-text("5876.78")');
    await go('/cad-studio/?model=assembly');await ready();
    await p.setInputFiles('#import',`${out}/nine.json`);
    await p.click('.manufacture button:text-is("Check all assembly pairs")');
    await p.waitForSelector('.manufacture:has-text("Assembly overlap"):has-text("5876.78")');
    assert.match(await file('#export','checked-nine.step'),/fit-override/);
  },
  async drillTypes({p,go,ready,click,file,shot}){
    await go('/cad-studio/?parts&new');await click('Box');await p.click('#part-apply');await ready();
    await p.click('#add-hole');await p.check('#hole-blind');
    await p.selectOption('#hole-head','bore');
    for(const [key,v] of Object.entries({depth:'3.5',mouth:'7',recess:'1.2'}))await p.fill('#dim-'+key,v);
    await p.uncheck('#hole-blind');await p.check('#hole-blind');
    await p.selectOption('#hole-head','sink');await p.fill('#dim-mouth','6');
    await p.selectOption('#hole-head','');await p.selectOption('#hole-head','bore');
    for(const [key,v] of Object.entries({depth:'3.5',mouth:'7',recess:'1.2'}))assert.equal(await p.inputValue('#dim-'+key),v);
    await p.setViewportSize({width:360,height:640});
    for(const id of ['dim-diameter','dim-x','dim-y','hole-accept']){
      await p.focus('#'+id);
      assert(await p.locator('#'+id).evaluate(el=>{
        const r=el.getBoundingClientRect();
        return [r.top+1,r.y+r.height/2,r.bottom-1].every(y=>document.elementFromPoint(r.x+r.width/2,y)===el);
      }),id);
    }
    await shot('drill-review');await p.check('#hole-accept');await p.click('#part-apply');await ready();
    await p.setViewportSize({width:1280,height:720});
    await file('#export','preserved.step');
    await p.uncheck('#hole-blind');await p.click('#part-apply');await ready();
    await file('#export','converted.step');
    await p.selectOption('#hole-head','');await p.click('#part-apply');await ready();
    await file('#export','plain.step');
  },
  async pending({p,go,project,ready,file}){
    await p.addInitScript(()=>{
      window.Worker=class extends Worker{
        constructor(...args){super(...args);
          this.addEventListener('message',e=>{
            if(window.hold&&e.isTrusted&&e.data.meta&&JSON.parse(e.data.meta).kind==='preview'){
              e.stopImmediatePropagation();window.hold=false;
              window.deliver=()=>this.dispatchEvent(new MessageEvent('message',{data:e.data}));
            }
          },true);
        }
      };
    });
    await go('/customizer/?model=washer');await ready();await project();
    await p.evaluate(()=>window.hold=true);
    await p.fill('[name="/bore"]','6.6');await p.press('[name="/bore"]','Tab');
    await p.waitForFunction(()=>window.deliver);
    assert.match(await p.innerText('#save-status'),/Draft pending/);
    await p.click('#projects');await file('#backup','pending.json');
    await p.click('#close-projects');await p.click('#cancel-changes');
    await p.evaluate(()=>window.deliver());await ready();
    await p.click('#projects');await file('#backup','cancelled.json');
    for(const f of ['pending','cancelled']){
      const doc=JSON.parse(await readFile(`${out}/${f}.json`)).documents[0];
      assert.equal(doc.revision,1);assert.equal(doc.design.parameters.bore,5.4);
    }
  },
  async holes({p,go,click,ready,file,shot}){
    await go('/cad-studio/?parts&new');
    await click('Box');
    await p.fill('#dim-width','40');
    await p.click('#part-apply');await ready();
    await p.click('#add-hole');
    await p.check('#hole-accept');await p.check('#hole-blind');
    assert(!await p.isVisible('#dim-z'));
    await click('Construction settings');
    for (const z of ['-1','-1.5']) {
      await p.fill('#dim-z',z);await p.click('#part-apply');
      await p.waitForSelector('#part-error:has-text("floor")');
      assert(await p.isDisabled('#export'));
    }
    await p.fill('#dim-z','0');await p.fill('#dim-x','50');
    await p.waitForSelector('.hole-plan:has-text("stock edge")');
    await p.click('#part-apply');await p.waitForSelector('#part-error:has-text("misses")');
    assert.doesNotMatch(await p.innerText('#part-error'),/Link \{/);
    await click('Review drill position · X and Y');await p.waitForSelector('#dim-x:focus');
    await click('Centre on stock · X 0.00, Y 0.00');
    await p.click('#part-apply');await ready();
    await p.waitForSelector('#dim-diameter');
    await p.fill('[aria-label="Filter history"]','drill');
    await p.click('.drill-group > .part-row');
    assert.equal(await p.getByText('Set output',{exact:true}).count(),0);
    await shot('group');
    await p.click('.jump-export');await p.selectOption('#format','step');
    await file('#export','blind.step');
    await p.fill('[aria-label="Filter history"]','');
    await p.click('#add-hole');await p.check('#hole-accept');
    await p.selectOption('#hole-head','bore');await click('Construction settings');
    await p.fill('#dim-x','10');await p.fill('#dim-z','2');await p.fill('#dim-overrun','3');
    await p.click('#part-apply');await p.waitForSelector('#part-error:has-text("recess")');
    await p.fill('#dim-z','0');await p.fill('#dim-x','20');
    await p.click('#part-apply');await p.waitForSelector('#part-error:has-text("edge")');
    await p.fill('#dim-x','10');await p.click('#part-apply');await ready();
    await p.click('.jump-export');await file('#export','counterbore.step');
    // Choosing the first group must restore its complete plate, not its cutter.
    await p.locator('.drill-group > .part-row').first().click();
    await click('Set output');await ready();await p.click('.jump-export');
    await file('#export','first-group.step');
  },
  async copies({ctx,p,go,project,ready,saved,click,file}){
    await go('/customizer/?model=washer');await ready();await project();
    await p.click('#projects');await p.click('#save-copy');await saved();await ready();
    if(!await p.isVisible('#library'))await p.click('#projects');
    await p.click('.project-browser summary');
    const original=p.getByRole('button',{name:/^Open New project · [a-f0-9]{6}$/});
    assert.equal(await original.count(),1);
    await p.click('#close-projects');
    const names=[];
    for(const n of ['6.6','7.7']){
      await p.fill('[name="/bore"]',n);await p.press('[name="/bore"]','Tab');
      await ready();await saved();await p.selectOption('#format','step');
      names.push(await file('#export',`copy-${n}.step`));
      if(names.length===1){
        await p.click('#projects');
        if(!await original.isVisible())await p.click('.project-browser summary');
        await original.click();await saved();await ready();
        if(await p.isVisible('#close-projects'))await p.click('#close-projects');
      }
    }
    assert.notEqual(...names);
    for(const name of names)assert.match(name,/-r2\.step$/);
    await p.click('#projects');await click('Duplicate document');await saved();await ready();
    await p.click('#close-projects');
    await p.fill('[name="/bore"]','8');await p.press('[name="/bore"]','Tab');
    await ready();await saved();
    const record=()=>p.evaluate(async()=>{
      const read=r=>new Promise((yes,no)=>{r.onsuccess=()=>yes(r.result);r.onerror=()=>no(r.error)});
      const db=await read(indexedDB.open('part-studio'));
      const rows=await read(db.transaction('projects').objectStore('projects').getAll());
      db.close();return rows.find(r=>JSON.parse(r.body).documents.length===2);
    });
    const before=await record();
    const other=await ctx.newPage(),prompts=[];
    other.on('dialog',d=>{prompts.push(d.message());return d.dismiss()});
    await other.goto(server.root+'/cad-studio/');
    await other.waitForSelector('#switch-document');await other.waitForSelector('#export:enabled');
    await p.bringToFront();
    await p.selectOption('#switch-document',{index:0});await saved();await ready();
    const after=await record();
    assert.equal(after.previous,before.previous);
    assert.equal(after.revision,before.revision);
    assert.equal(after.selected,JSON.parse(before.body).documents[0].id);
    await other.bringToFront();
    await Promise.all([other.waitForEvent('download'),other.click('#export')]);
    assert.deepEqual(prompts,[]);
    await p.reload();await p.waitForSelector('#switch-document');await ready();
    assert.equal(await p.inputValue('#switch-document'),after.selected);
    await p.bringToFront();
    await p.fill('[name="/bore"]','7');await p.press('[name="/bore"]','Tab');
    await ready();await saved();assert.equal((await record()).revision,before.revision+1);
    await other.bringToFront();
    await other.waitForSelector('#save-status:has-text("Saved version changed")');
    await Promise.all([other.waitForEvent('download'),other.click('#export')]);
    assert.deepEqual(prompts,[]);await other.close();
  },
  async capacity({p,go,project,ready,saved,click,file}){
    await go('/customizer/?model=washer');await ready();await project();
    await p.click('#projects');
    await click('Duplicate document');await saved();await ready();
    await click('Trash document');await saved();await ready();
    await click('Make compact copy without trash');
    await p.waitForSelector('#save-status:has-text("Session only")');await ready();
    await file('#backup','compact.json');
    const compact=JSON.parse(await readFile(`${out}/compact.json`));
    assert.equal(compact.documents.length,1);assert(!compact.documents[0].trashed);
    await p.reload();await p.waitForSelector('#switch-document');await ready();
    await p.click('#projects');await file('#backup','source.json');
    const source=JSON.parse(await readFile(`${out}/source.json`));
    assert.notEqual(source.id,compact.id);assert.equal(source.documents.length,2);
  },
  async review({p,go,ready,click,shot}){
    await p.setViewportSize({width:360,height:640});
    await go('/cad-studio/?parts');await ready();
    await p.click('#show-inspector');await p.fill('#dim-width','24');
    const shared=p.getByRole('button',{name:'Change shared size'}).first();
    await shared.waitFor();
    assert(await shared.evaluate(el=>{
      const box=el.getBoundingClientRect();return el.contains(document.elementFromPoint(box.x+10,box.y+10));
    }));
    await shared.click();await click('Go to Apply');await p.waitForSelector('#review-edit:focus');
    assert.match(await p.innerText('.draft-impact'),/width, depth, height: 10.0mm → 24mm\s+Affects: Block/);
    for (const id of ['.draft-impact','#part-apply','#part-cancel']){
      assert(await p.locator(id).evaluate(el=>{
        const r=el.getBoundingClientRect();
        return [r.top+3,r.bottom-3].every(y=>el.contains(document.elementFromPoint(r.x+r.width/2,y)));
      }),id);
    }
    await shot('shared-review');
    await p.click('#part-cancel');await p.click('#show-history');
    await p.waitForFunction(()=>{
      const row=document.querySelector('.feature-tree .part-row[aria-pressed=true]');
      const r=row.getBoundingClientRect();return row.contains(document.elementFromPoint(r.x+5,r.y+5));
    });
    await p.click('#all-operations');await click('Show tree');await p.waitForSelector('#feature-tree');
  },
  async keys({p,go,ready,shot}){
    await go('/cad-studio/?parts');await ready();
    await p.keyboard.press('F6');await p.waitForSelector('#model-preview:focus');
    await p.keyboard.press('/');await p.waitForSelector('#find-operation:focus');
    await p.keyboard.press('Escape');
    await p.locator('footer').getByText('History',{exact:true}).click();
    await p.fill('#dim-width','45');
    await p.waitForSelector('main[data-left=false]');
    await p.getByRole('button',{name:'Change shared size'}).first().click();
    assert.match(await p.innerText('.draft-impact'),/width, depth, height: 10.0mm → 45mm/);
    await p.click('#detach-depth');
    await p.waitForSelector('.dimensions-grid:has-text("Shared by 2 dimensions here")');
    await p.locator('#dim-depth').fill('12');
    assert.equal(await p.inputValue('#dim-width'),'45');
    assert.equal(await p.inputValue('#dim-height'),'45');
    assert.match(await p.innerText('.draft-impact'),/width, height: 10.0mm → 45mm/);
    await p.waitForSelector('footer output:has-text("applied build")');
    await shot('draft');
    await p.click('#part-cancel');await ready();
    await p.locator('footer').getByText('Inspector',{exact:true}).click();
    await p.waitForSelector('main[data-right=false]');
    await p.getByRole('button',{name:/Width 10 mm/}).first().click();
    await p.waitForSelector('#dim-width:focus');
    await go('/customizer/?model=washer');await ready();
    await p.fill('[name="/bore"]','99');await p.press('[name="/bore"]','Tab');
    await p.waitForSelector('.inputs:has-text("Enter at most 75")');
  },
  async hardware({p,go,ready,click,file,saved,dialogs,shot,decline}){
    await go('/customizer/?model=enclosure');await ready();
    await p.click('#hardware-inputs summary');
    for(const [key,value] of Object.entries({width:60,depth:32,height:20}))await p.fill(`#hardware-${key}`,String(value));
    await p.click('#prepare');await p.click('#arrange');await p.click('#save-plan');
    await p.waitForSelector('.prepare-tools:has-text("Plan saved locally")');
    assert(dialogs.some(d=>d.includes('Include private hardware')));
    await click('← Design');await p.reload();await p.waitForSelector('#switch-document');await ready();
    assert.equal(await p.inputValue('#hardware-width'),'60');
    await p.click('#hardware-inputs summary');await p.fill('#hardware-width','95');
    assert.match(await p.innerText('#save-status'),/tab only/);
    await click('Review dimensions');await p.waitForSelector('[name="/width"]:focus');
    await p.keyboard.press('Control+s');await saved();
    await p.click('#projects');await file('#backup','case.json');
    assert.deepEqual(JSON.parse(await readFile(`${out}/case.json`)).documents[0].hardware_mm,[95,32,20]);
    await p.click('#close-projects');
    const downloads=[];
    p.on('download',d=>downloads.push(d.suggestedFilename()));
    decline();await Promise.all([p.waitForEvent('dialog'),p.click('#export')]);
    assert.match(dialogs.at(-1),/test prototype/);
    await p.click('#prepare');
    await p.waitForSelector('.placement-status:has-text("Fit conflict")');
    await shot('conflict');
    decline();await p.click('#export-plate');
    await p.waitForSelector('.prepare:has-text("Download cancelled")');
    assert.deepEqual(downloads,[]);
    assert.match(await file('#export-plate','override.3mf'),/fit-override/);
    assert.equal(downloads.length,1);
    assert(dialogs.some(d=>d.includes('test prototype')));
    await click('← Design');
    if(!await p.isVisible('#hardware-width'))await p.click('#hardware-inputs summary');
    await p.fill('#hardware-width','');await p.keyboard.press('Control+s');
    await p.waitForSelector('#library:has-text("Complete the three hardware measurements")');
    decline();await click('Reload saved');assert(dialogs.at(-1).includes('Discard the hardware changes'));
    assert.equal(await p.inputValue('#hardware-width'),'');
    await click('Reload saved');
    await p.waitForFunction(()=>document.querySelector('#hardware-width')?.value==='95');
  },
  async coupon({ctx,p,go,ready,saved,project,click,file}){
    await go('/customizer/?model=modular-subrack');await ready();
    await click('Fit coupon');await p.waitForSelector('#prototype:enabled');await project();
    const tabs=[];
    for(const app of ['customizer','cad-studio']){
      const b=await ctx.newPage();await b.goto(`${server.root}/${app}/`);
      await b.waitForSelector('#prototype:enabled');tabs.push(b);
    }
    await p.bringToFront();await p.selectOption('#bore_dmm','38');await p.click('#rack-apply');
    await saved();await ready();
    assert.match(await file('#prototype','coupon.zip'),/-r2\.prototype\.zip$/);
    for(const b of tabs){
      await b.bringToFront();
      const downloads=[];b.on('download',d=>downloads.push(d));
      const dialog=b.waitForEvent('dialog').then(async d=>{assert.match(d.message(),/Export this tab.*r1/);await d.dismiss()});
      await Promise.all([dialog,b.click('#prototype')]);
      assert.deepEqual(downloads,[]);
    }
  },
  async assembly({p,go,ready,click,file,shot}){
    await go('/cad-studio/?model=assembly');await ready();
    await click('Duplicate');await p.waitForSelector('#confirm-insert:enabled');
    const x=await p.inputValue('#insert-x');
    assert(+x>72);
    await p.fill('#insert-x','20');
    await p.waitForSelector('.inputs:has-text("Assembly overlap")');await shot('placement');
    await p.fill('#insert-x',x);await p.click('#confirm-insert:enabled');await ready();
    assert.equal(await p.locator('[data-instance]').count(),5);
    await file('#save','assembly.json');await file('#export','assembly.step');
  },
  async snapshot({p,go,ready,saved,project,file,shot}){
    await go('/customizer/?model=washer');await ready();
    await p.fill('[name="/bore"]','8');await p.press('[name="/bore"]','Tab');
    await ready();await project();
    await p.click('#create');await p.click('#create-assembly');await ready();await saved();
    assert.match(await p.innerText('#insert-0'),/Ø8 mm/);
    await p.click('#insert-0');await p.waitForSelector('#confirm-insert:enabled');
    await shot('snapshot');
    await p.click('#confirm-insert');await ready();await saved();await file('#save','snapshot.json');
    const doc=JSON.parse(await readFile(`${out}/snapshot.json`));
    assert.equal(doc.parameters.definitions.at(-1).component.parameters.bore,8);
  },
  async phone({p,go,ready,shot,click}){
    await p.setViewportSize({width:390,height:844});
    await go('/customizer/');await p.waitForSelector('#component-library');
    assert.match(await p.title(),/Component library/);
    await p.fill('#component-search','spacers');await p.waitForSelector('#create-washer');
    await p.click('#projects');assert.equal(await p.locator('#configuration-download').count(),0);
    await p.click('#close-projects');await p.click('#create-washer');await ready();
    await shot('washer');
    await p.click('#prepare');await click('Copies');await p.fill('#quantity','6');await click('Set quantity');await p.click('#arrange');
    await click('Zoom to copy');await shot('zoom');
    assert((await p.locator('.prep-copy').first().boundingBox()).width>=44);
    await p.focus('#arrange');await p.keyboard.press('Tab');await p.waitForSelector('.skip-download:focus');
    await p.keyboard.press('Enter');await p.waitForSelector('#export-plate:focus');
    await shot('phone-download');
    await go('/cad-studio/?parts');await ready();await shot('history');
    await p.click('#show-inspector');await p.click('#measure');await shot('measure');
    assert(!await p.isVisible('.dimension-dock'));
    await p.getByText('Enter a point',{exact:false}).first().click();
    const fields=p.locator('details:has(summary:text("Enter a point")) input');
    for(let i=0;i<3;i++)await fields.nth(i).fill('0');
    await click('Set point A');await fields.first().fill('5');await click('Set point B');
    assert.match(await p.innerText('#distance'),/5.000 mm/);
  },
};
try{
  for(const [name,run] of Object.entries(cases)){
    if(process.argv.length>3&&!process.argv.slice(3).includes(name))continue;
    const ctx=await browser.newContext({viewport:{width:1440,height:900},hasTouch:['phone','touch'].includes(name),isMobile:name==='touch'});
    ctx.setDefaultTimeout(12000);
    ctx.on('page',page=>page.on('pageerror',e=>errors.push(e.message)));
    const p=await ctx.newPage(),dialogs=[];
    let dismiss=false;
    const decline=()=>{dismiss=true};
    p.on('dialog',d=>{
      dialogs.push(d.message());
      if(dismiss){dismiss=false;return d.dismiss()}
      return d.accept(d.type()==='prompt'?'Variant':undefined);
    });
    const go=path=>p.goto(server.root+path);
    const click=name=>p.getByRole('button',{name,exact:true}).click();
    const saved=()=>p.waitForSelector('#save-status:text-is("Saved locally")');
    const ready=()=>p.waitForSelector('#prepare:enabled');
    const project=async()=>{await p.keyboard.press('Control+s');await click('Save locally');await saved();await ready()};
    const file=async(selector,name)=>{
      const [d]=await Promise.all([p.waitForEvent('download'),p.click(selector)]);
      await d.saveAs(`${out}/${name}`);return d.suggestedFilename();
    };
    const shot=async label=>{
      await p.screenshot({path:`${out}/${label}.png`});
      assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    };
    try{
      await run({p,ctx,go,click,ready,project,saved,file,shot,dialogs,decline});
      assert.deepEqual(errors,[]);console.log(name,'passed');
    }catch(e){
      console.error(name,errors,dialogs,(await p.innerText('body')).slice(-1100));
      await p.screenshot({path:`${out}/${name}-failure.png`});throw e;
    }finally{await ctx.close()}
  }
}finally{await browser.close();server.close()}
