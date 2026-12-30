// DIST=isolated/site node scripts/inspect8.mjs FRESH_DIR [customizer|cad-studio]
import assert from 'node:assert/strict';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {PNG} from 'pngjs';
import {diagnostics, serve, session} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const [root, app='customizer'] = process.argv.slice(2);
assert(['customizer','cad-studio'].includes(app));
assert.deepEqual(readdirSync(process.env.DIST).sort(), ['cad',app]);
mkdirSync(root);
const server = await serve(process.env.DIST);
const custom = app === 'customizer';
const cases = [];
const button = (p,name) => p.getByRole('button',{name,exact:true});
const frame = p => p.evaluate(()=>probe.frames()[0]);
const settle = p => p.evaluate(()=>probe.settle());

async function accepted(p,model,after=0) {
  await p.waitForFunction(([model,after])=>{
    const e=probe.engine();
    return e?.can_export && e.accepted>after && e.accepted===e.revision &&
      e.manifest.configuration.model===model && probe.frames()[0]?.revision===e.accepted &&
      document.querySelector('#bundle:enabled');
  },[model,after]);
  return p.evaluate(()=>probe.engine().manifest);
}

async function bundle(p,name) {
  if (await p.isVisible('[data-panel="export-heading"]')) await p.click('[data-panel="export-heading"]');
  assert.equal(await p.inputValue('#target'),'*');
  const [file]=await Promise.all([p.waitForEvent('download'),p.click('#bundle')]);
  await file.saveAs(join(root,name+'.zip'));
  assert.equal(await file.failure(),null);
  await p.locator('#bundle:enabled').waitFor();
}

async function inspect(p,row,job) {
  if (row.name==='narrow') await p.click('[data-panel="assembly-heading"]');
  const canvas=p.locator('.stage canvas');
  const original=await canvas.screenshot();
  await p.selectOption('#orientation','Top');
  await settle(p);
  const top=await canvas.screenshot();
  assert(!top.equals(original),'Camera did not move');
  await p.click('[data-part=lid]');
  assert.equal(await p.getAttribute('[data-part=lid]','aria-pressed'),'true');
  await p.click('#isolate-part');
  await p.waitForFunction(n=>probe.frames()[0].triangles===n,job.parts[1].triangles);
  assert.equal(await p.locator('.part input:checked').count(),1);
  assert.equal(await p.innerText('#print-quantity'),'Design: 2 parts');
  await p.getByText('Preview bounds · approximate',{exact:true}).click();
  assert.match(await p.innerText('.output'),/preview bounds/);
  assert.match(await p.innerText('.output'),/Faceted preview sizes are approximate\. Use design dimensions for fit/);
  assert.match(await p.innerText('.manufacture'),/Includes hidden parts: Base/);
  assert.match(await p.innerText('#bundle'),/Whole design ×2/);
  if(custom) {
    assert.equal(await p.innerText('#nominal-fit'),'Design 96 × 64 × 32 mm · lid gap 0.25 mm per side');
    await p.click('#measure');
    await canvas.scrollIntoViewIfNeeded();
    const {x,y,width,height}=await canvas.boundingBox();
    for (const sign of [-1,1]) {
      await p.mouse.click(x+width/2+sign*Math.min(width,height)*.17,y+height/2);
      await settle(p);
    }
    row.measurement=await p.innerText('#distance');
    const points=[...row.measurement.matchAll(/[AB] \(mesh\) ([\d.-]+), ([\d.-]+), ([\d.-]+)/g)]
      .map(m=>m.slice(1).map(Number));
    assert.equal(points.length,2,row.measurement);
    const length=Number(row.measurement.match(/Mesh estimate · ([\d.]+) mm/)?.[1]);
    assert(length>5 && length<96 && Math.abs(length-Math.hypot(...points[0].map((v,i)=>v-points[1][i])))<.003);
    assert(points.every(([x,y,z])=>x>=0 && x<=96 && y>=0 && y<=64 && z>=26.599 && z<=32.001));
    assert.equal(await p.locator('[data-marker]').count(),2);
    await p.screenshot({path:join(root,row.name+'-measurement.png'),fullPage:true});
    await p.click('#measure');
    await p.click('#explode');
    assert(await p.isDisabled('#measure'));
    await p.click('#explode');
    assert(await p.isEnabled('#measure'));
  } else {
    assert.equal(await p.locator('.parameter-form,#nominal-fit').count(),0);
    assert(await p.isEnabled('#measure'));
  }
  const before=await canvas.screenshot();
  await p.click('summary[title="Display settings"]');
  await p.fill('#clip-height','28');
  await p.click('summary[title="Display settings"]');
  await p.locator('#clear-clip').waitFor();
  assert(await p.isDisabled('#measure'));
  await settle(p);
  const clipped=await canvas.screenshot();
  assert(!before.equals(clipped),'Clipping did not affect the rendered lid');
  row.frame=await frame(p);
  assert.equal(row.frame.revision,job.revision);
  assert.equal(row.frame.triangles,job.parts[1].triangles);
  await p.screenshot({path:join(root,row.name+'-clip.png'),fullPage:true});
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
}

async function reviewControls(p,row,grid) {
  const copy=p.locator('#copy-1');
  await copy.scrollIntoViewIfNeeded();
  await settle(p);
  assert(await copy.isDisabled());
  const poses=()=>p.locator('#bed .prep-copy').evaluateAll(nodes=>nodes.map(n=>[n.id,n.getAttribute('style')]));
  const before=await poses();
  assert.deepEqual(before.map(([id])=>id),['copy-1','copy-2']);
  const {x,y,width,height}=await copy.boundingBox();
  await copy.evaluate(n=>n.addEventListener('pointerdown',e=>window.down=e.isTrusted,{capture:true}));
  await p.mouse.move(x+width/2,y+height/2);
  await p.mouse.down();
  try {
    await p.mouse.move(x+width/2+17,y+height/2-13,{steps:5});
    await settle(p);
    assert(await p.evaluate(()=>window.down),'Missing trusted pointer event');
    assert.deepEqual(await poses(),before);
  } finally {await p.mouse.up();}
  await settle(p);
  assert.deepEqual(await poses(),before);
  assert(await p.isDisabled('#plan-undo'));
  await button(p.locator('#workspace'),'Perspective').click();
  const expected=grid.parts.filter(part=>['plate','bin-1'].includes(part.id))
    .reduce((n,part)=>n+part.triangles,0);
  const view=p.locator('#workspace [data-copies="2"]');
  const canvas=view.locator('canvas');
  await canvas.scrollIntoViewIfNeeded();
  assert.equal(Number(await view.getAttribute('data-triangles')),expected);
  await settle(p);
  const {data}=PNG.sync.read(await canvas.screenshot());
  let teal=0;
  for(let i=0;i<data.length;i+=4) if(data[i+1]-data[i]>35 && data[i+2]>data[i+1]-10) teal++;
  assert(teal>1000,'Expected visible plate geometry');
  row.stale={poses:before,triangles:expected};
  await p.screenshot({path:join(root,'review-perspective.png')});
  await button(p.locator('#workspace'),'Bed view').click();
  assert.deepEqual(await poses(),before);
  assert(await p.isDisabled('#plan-undo') && await p.isDisabled('#export-plates'));
}

async function more(p,row,job) {
  if(row.name==='narrow') {
    // Clip state and picks belong to the old opening, even for an import.
    const project=JSON.parse(readFileSync('examples/prepare-small.cadproject.json'));
    const doc=project.documents[0];
    doc.revision++;
    doc.design.parameters.bins.find(b=>b.id==='c').bin.height=4;
    await p.click('#projects');
    await p.getByLabel('Open in session',{exact:true}).setInputFiles({
      name:'older-plan.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(project)),
    });
    const grid=await accepted(p,'gridfinity-layout',job.revision);
    await p.click('#close-projects');
    assert.match(await p.innerText('footer'),/Build:\s*Ready · build \d+/);
    assert.equal(await p.locator('#clear-clip,#distance,[data-marker],#restore-parts').count(),0);
    assert.equal(await p.inputValue('#clip-height'),'');
    await p.click('#prepare');
    await p.locator('#copy-review').waitFor();
    row.review=await p.innerText('#copy-review');
    assert.equal(row.review,'Keep 5 copies · reset 1 placement · 0 excluded · remove 0 · add 0 unplaced');
    assert(await p.locator('.prepare').evaluate(el=>el.scrollWidth<=el.clientWidth));
    for (const id of ['printer','arrange','save-plan','export-plate','export-plates'])
      assert(await p.isDisabled('#'+id),id);
    await p.screenshot({path:join(root,'review.png')});
    await reviewControls(p,row,grid);
    await button(p,'Review and reconcile').click();
    await p.locator('.placement-status').filter({hasText:'1 copy awaiting placement'}).waitFor();
    await button(p,'Plan tools').click();
    await p.click('#plan-undo');
    await p.locator('#copy-review').waitFor();
    assert(await p.isDisabled('#export-plates'));
    return;
  }
  await p.click('#clear-clip');
  assert.equal(await p.inputValue('#clip-height'),'');
  await p.click('#restore-parts');
  await p.waitForFunction(n=>probe.frames()[0].triangles===n,job.triangles);
  if (!custom) return;
  await p.click('#measure');
  await p.waitForSelector('#measure-hint');
  await settle(p);
  const stage=p.locator('.stage canvas');
  const box=await stage.boundingBox();
  for (const sign of [-1,1]) {
    // Both samples lie on the lid, clear of the row of ventilation slots.
    await p.mouse.click(box.x+box.width/2+sign*box.width*.24,box.y+box.height/2);
    await p.waitForSelector(`[data-marker="${sign<0?'A':'B'}"]`);
  }
  await p.locator('#distance').filter({hasText:'Mesh estimate'}).waitFor();
  assert.equal(await p.locator('[data-marker]').count(),2);
  const input=p.locator('input[name="/width"]').first();
  await input.fill('1');
  await p.locator('#stale-preview').waitFor();
  assert.equal(await p.locator('#distance,#nominal-fit,#print-quantity,[data-marker]').count(),0);
  assert(await p.isDisabled('#bundle'));
  await p.click('#cancel-changes');
  await p.locator('#measure[aria-pressed=false]:enabled').waitFor();
  assert.equal(await p.locator('#distance,[data-marker]').count(),0);
  await p.selectOption('#model','gridfinity-layout');
  const grid=await accepted(p,'gridfinity-layout');
  await p.click('[data-part=bin-3]');
  await p.click('#isolate-part');
  await p.waitForFunction(n=>probe.frames()[0].triangles===n,grid.parts.find(b=>b.id==='bin-3').triangles*2);
  assert.equal(await p.innerText('#print-quantity'),'Design: 5 parts');
  await p.getByText('Isolation shows every copy of this part.').waitFor();
  await p.click('#restore-parts');
  await p.click('[data-part=bin-2]');
  await p.click('#isolate-part');
  await p.click('#cell-0-0');
  await button(p.locator('#grid-editor'),'Remove').click();
  const smaller=await accepted(p,'gridfinity-layout',grid.revision);
  assert.deepEqual(smaller.instances.map(i=>[i.id,smaller.parts[i.part].id]),
    [['plate','plate'],['b','bin-1'],['c','bin-2'],['d','bin-2']]);
  row.visibility=await p.locator('.part input:checked').evaluateAll(nodes=>
    nodes.map(n=>n.closest('.part').querySelector('[data-part]').dataset.part));
  await p.selectOption('#model','nuc-rackmount');
  const nuc=await accepted(p,'nuc-rackmount');
  await p.locator('[data-path="/show_devices"] input[type=checkbox]').check();
  const devices=await accepted(p,'nuc-rackmount',nuc.revision);
  assert.equal(devices.instances.length,4);
  assert.equal(await p.innerText('#print-quantity'),'Design: 2 parts · 2 references excluded');
  await p.click('[data-part=nuc7]');
  await p.click('#isolate-part');
  assert.equal(await p.locator('.part input:checked').count(),1);
  assert.equal(await p.locator('#target option[value=nuc7],#target option[value=nuc8]').count(),0);
  await bundle(p,'devices');
  await p.click('#prepare');
  await p.locator('#bed').waitFor();
  assert.equal(await p.locator('.prep-row').count(),2);
  await button(p,'← Design').click();
  await p.evaluate(()=>{window.pausePreview=true;});
  await p.locator('[data-path="/show_devices"] input[type=checkbox]').uncheck();
  await p.waitForFunction(()=>window.releasePreview);
  const retired=p.locator('[data-part=nuc8]');
  row.disabled=await retired.isDisabled();
  if(!row.disabled) await retired.click();
  await p.evaluate(()=>window.releasePreview());
  const restored=await accepted(p,'nuc-rackmount',devices.revision);
  assert.equal(restored.instances.length,2);
  row.obsolete=await p.locator('#isolate-part').count();
  if(row.obsolete) await p.click('#isolate-part');
  row.remaining=await p.locator('.part input:checked').count();
  assert.deepEqual(row.visibility,['plate','bin-1','bin-2']);
  assert.deepEqual([row.disabled,row.obsolete,row.remaining],[true,0,2]);
  assert.equal(await button(p,'Clear selection').count(),0);
  await p.selectOption('#model','modular-subrack');
  await accepted(p,'modular-subrack');
  assert.equal(await p.innerText('#print-quantity'),'Design: 5 parts · 4 references excluded');
  await p.click('#prepare');
  await p.selectOption('#printer','Custom');
  for(const name of ['Width','Depth','Height']) {
    const field=p.locator('#workspace').getByLabel(name,{exact:true});
    await field.fill('600');
    await field.press('Tab');
  }
  await p.getByText(/600 × 600 × 600 · usable 590 × 590/).waitFor();
  await p.click('#arrange');
  row.denial=await p.innerText('#restricted-stock');
  assert.match(row.denial,/cannot be exported/);
  assert.doesNotMatch(await p.innerText('.placement-status'),/Try another plate/);
  assert(await p.isDisabled('#export-plate') && await p.isDisabled('#export-plates'));
  await p.screenshot({path:join(root,'denied.png')});
}

try {
  for (const name of ['control','desktop','narrow']) {
    const {page:p,browser,errors}=await session({noGpu:true});
    const row={name,errors,requests:[]};
    cases.push(row);
    try {
      await p.setViewportSize(name==='narrow'?{width:390,height:844}:{width:1440,height:960});
      await p.addInitScript(observe);
      await p.addInitScript(()=>{
        window.Worker=class extends Worker {
          constructor(...args) {
            super(...args);
            this.addEventListener('message',e=>{
              if (!window.pausePreview || !e.data.meta || JSON.parse(e.data.meta).kind!=='preview') return;
              e.stopImmediatePropagation();
              window.pausePreview=false;
              window.releasePreview=()=>this.dispatchEvent(new MessageEvent('message',{data:e.data}));
            },true);
          }
        };
      });
      p.on('response',r=>{if(!r.ok())errors.push(r.status()+' '+r.url());});
      p.on('request',r=>row.requests.push(r.url()));
      await p.goto(`${server.root}/${app}/?debug&model=enclosure`);
      const job=await accepted(p,'enclosure');
      row.renderer=await diagnostics(p);
      assert.match(row.renderer.adapter,/SwiftShader/);
      row.initial=await frame(p);
      await bundle(p,name+'-before');
      if(name!=='control') await inspect(p,row,job);
      await bundle(p,name+'-after');
      assert.deepEqual(await accepted(p,'enclosure'),job);
      row.traffic=await p.evaluate(()=>probe.traffic);
      assert.equal(row.traffic.filter(t=>t.kind==='build').length,1);
      assert.deepEqual(row.traffic.filter(t=>t.kind==='export').map(t=>[t.revision,t.ext]),
        [[job.revision,'zip'],[job.revision,'zip']]);
      if(name!=='control') await more(p,row,job);
      assert.deepEqual(p.workers().map(w=>w.url()),[`${server.root}/${app}/engine-worker.js`]);
      assert(row.requests.every(url=>url.startsWith(`${server.root}/${app}/`)||url.startsWith(server.root+'/cad/')));
      assert.deepEqual(errors,[]);
      console.log('PASS',app,name,row.requests.length,'local requests');
    } catch(e) {
      row.failure=e.stack;
      await p.screenshot({path:join(root,'failure.png'),fullPage:true}).catch(()=>{});
      throw e;
    } finally {await browser.close();}
  }
} finally {
  server.close();
  writeFileSync(join(root,'inspect8.json'),JSON.stringify(cases,null,2)+'\n');
}
