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
    await p.click('#part-apply');await p.waitForSelector('#part-error:has-text("misses")');
    assert.doesNotMatch(await p.innerText('#part-error'),/Link \{/);
    await click('Centre on X 0, Y 0');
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
    const ctx=await browser.newContext({viewport:{width:1440,height:900},hasTouch:name==='phone'});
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
