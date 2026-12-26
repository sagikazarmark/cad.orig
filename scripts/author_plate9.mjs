// Start in a blank Studio part. Only the first extrusion publishes the
// staged dimensions and outline; subsequent edits go through part history.
export async function plate({page:p, checkpoint, shot}) {
  const id = key => p.locator('#'+key);
  const click = key => id(key).click();
  const fill = (key,value) => id(key).fill(String(value));
  const choose = (key,value) => id(key).selectOption(value);
  const closed = () => p.locator('#draw-contour[data-code="closed"]').waitFor();

  // Apply can leave the previous result on screen during geometry checks.
  // Wait for a new accepted build even for commands without a draft (Undo).
  async function commit(control='part-apply') {
    const before = await p.locator('main').evaluate(el => JSON.parse(el.dataset.engine).revision);
    await click(control);
    await p.waitForFunction(before => {
      const error = document.querySelector('#draw-error, #part-error');
      if (error) throw Error(error.textContent);
      const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
      return e.revision>before && e.accepted===e.revision && e.manifest?.revision===e.revision &&
        e.can_export && document.querySelector('#save:enabled') &&
        !document.querySelector('#drawing, #part-apply, #profile-check');
    },before);
  }

  async function begin() {
    await click('new-sketch');
    await p.locator('dialog#drawing:modal').waitFor();
    await choose('sketch-plane','xy');
  }

  async function draw(tool,fields,construction=false) {
    await click('draw-'+tool);
    await id('draw-construction').setChecked(construction);
    for (const [key,value] of Object.entries(fields)) await fill('draw-'+key,value);
    await click('draw-add');
  }

  async function solve(freedom,code='solved') {
    const attr = freedom===null ? ':not([data-freedom])' : `[data-freedom="${freedom}"]`;
    await p.locator(`#draw-solve[data-code="${code}"]${attr}`).waitFor();
  }

  async function rule(kind,a,freedom,{b,value,code}={}) {
    await choose('rule-kind',kind);
    await choose('rule-a',a);
    if (b) await choose('rule-b',b);
    if (value) await choose('rule-value',value);
    await click('rule-add');
    await solve(freedom,code);
  }

  async function stage(rows,first=0) {
    await click('stage-parameters');
    for (const [i,[symbol,text]] of rows.entries()) {
      await fill('symbol-'+(first+i),symbol);
      await fill('expression-'+(first+i),text);
    }
    await id('part-apply').filter({hasText:'Stage dimensions'}).click();
    await id('part-apply').waitFor({state:'detached'});
  }

  await stage([
    ['width','80mm'], ['height','50mm'], ['depth','6mm'], ['x','width - 12mm'],
    ['y','15mm'], ['dia','8mm'], ['radius','3mm'], ['plus','width + 1mm'],
  ]);

  await begin();
  await draw('rectangle',{u:0,v:0,u2:80,v2:50});
  await solve(8);
  await click('draw-fit');
  await rule('fixed','sp1',6);
  await rule('horizontal','sl1',5);
  await rule('vertical','sl2',4);
  await rule('horizontal','sl3',3);
  await rule('vertical','sl4',2);
  const width = {b:'sp2',value:'p1'};
  await rule('distance_u','sp1',1,width);
  await rule('distance_v','sp2',0,{b:'sp3',value:'p2'});

  // Exercise the repeated and incompatible widths without publishing either.
  await rule('distance_u','sp1',0,{...width,code:'redundant'});
  await shot?.('plate-redundant');
  await rule('distance_u','sp1',null,{b:'sp2',value:'p8',code:'sketch.conflict'});
  await id('draw-solve').filter({hasText:'residual 1 mm'}).waitFor();
  await p.locator('#draw-finish:disabled').waitFor();
  await shot?.('plate-conflict');
  await click('draw-undo');
  await solve(0,'redundant');
  await click('draw-undo');
  await solve(0);
  await closed();
  await shot?.('plate-outline');
  await click('draw-finish');
  await id('drawing').waitFor({state:'detached'});
  // The conflict probe no longer drives a rule. Reuse its staged row so
  // the first committed part contains only the eight production dimensions.
  await stage([['setback','2mm']],7);
  await click('add-extrude');
  await choose('profile','sr1');
  await choose('direction','positive');
  await fill('dim-depth','depth');
  await commit();
  const stock = await checkpoint('plate-stock');

  // A construction line supplies the two points. The circle shares its end,
  // and Fix keeps the origin when the temporary line is deleted.
  await begin();
  await draw('line',{u:0,v:0,u2:68,v2:15},true);
  await solve(4);
  await rule('fixed','sp5',2);
  await draw('circle',{u:68,v:15,radius:4});
  await solve(3);
  await choose('draw-selection','sl5');
  await click('draw-delete');
  await p.locator('#draw-selection option[value="sl5"]').waitFor({state:'detached'});
  await solve(3);
  await closed();
  await click('draw-fit');
  await shot?.('plate-free-circle');
  await rule('distance_u','sp5',2,{b:'sp6',value:'p4'});
  await rule('distance_v','sp5',1,{b:'sp6',value:'p5'});
  await rule('diameter','sc1',0,{value:'p6'});
  await closed();
  await shot?.('plate-bore-sketch');
  await commit('draw-finish');
  await click('sketch-pocket');
  await choose('profile','sr2');
  await choose('direction','negative');
  await choose('pocket-depth','through_all');
  await id('dim-depth').waitFor({state:'detached'});
  await commit();
  const bore = await checkpoint('plate-bore');

  async function saveEdge(point) {
    await click('select-edge');
    await click('pick-edge-'+point);
    await p.locator(`#pick-choice[data-member="${point}"]`).waitFor();
    await commit();
    await p.locator(`#saved-selection[data-member="${point}"][data-target="${bore.parameters.root.id}"]`).waitFor();
    return p.locator('.part-row[aria-pressed="true"]').getAttribute('title');
  }

  async function finish(selection,point,key,name) {
    await click('finish-from-'+selection);
    await p.locator(`#finish-edge[data-member="${point}"]`).waitFor();
    await fill('dim-'+key,key);
    await shot?.('plate-edge-'+name);
    await commit();
  }

  // Both references must be saved on the unrounded pocket output.
  const [a,,c] = stock.parameters.history.find(f => f.op.sketch).op.sketch.points;
  const front = await saveEdge(a.id);
  const back = await saveEdge(c.id);
  await finish(front,a.id,'radius','a');
  await checkpoint('plate-fillet');
  await finish(back,c.id,'setback','c');
  const narrow = await checkpoint('plate-80');
  const driver = narrow.parameters.parameters.find(row => row.symbol==='width');
  await click('row-'+driver.id);
  await fill('part-text','100mm');
  await commit();
  await checkpoint('plate-100');
  await commit('part-undo');
  await checkpoint('plate-undo');
  await commit('part-redo');
  return await checkpoint('plate-redo');
}
