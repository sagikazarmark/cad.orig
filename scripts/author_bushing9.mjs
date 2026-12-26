// Start in a fresh blank Studio part. The caller collects each accepted design.
export async function bushing({page:p,checkpoint,shot}) {
  const byId = id => p.locator('#'+id);
  const click = id => byId(id).click();
  const choose = (id,value) => byId(id).selectOption(value);
  const fill = (id,value) => byId(id).fill(String(value));
  const solved = freedom =>
    p.locator(`#draw-solve[data-code="solved"][data-freedom="${freedom}"]`).waitFor();

  // The old preview can still be ready while Studio checks a proposed edit.
  async function commit(button) {
    const before = await p.locator('main').evaluate(el => JSON.parse(el.dataset.engine).revision);
    await click(button);
    await p.waitForFunction(before => {
      const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
      return e.revision > before && e.accepted === e.revision && e.can_export &&
        e.manifest?.revision === e.revision && e.manifest.configuration.model === 'solid-part' &&
        document.querySelector('#save:enabled') && !document.querySelector('header[inert]');
    },before,{timeout:20000});
  }

  async function line(start,end,construction=false) {
    await click('draw-line');
    await byId('draw-construction').setChecked(construction);
    const coords = [...start,...end];
    for (const [i,key] of ['u','v','u2','v2'].entries()) await fill('draw-'+key,coords[i]);
    await click('draw-add');
  }

  // Stage both drivers with the sketch so the first solid is fully constrained.
  await click('stage-parameters');
  await fill('symbol-0','radius');
  await fill('expression-0','7mm');
  await fill('symbol-1','height');
  await fill('expression-1','20mm');
  await byId('part-apply').filter({hasText:'Stage dimensions'}).click();
  await byId('part-apply').waitFor({state:'detached'});

  await click('new-sketch');
  await p.locator('dialog#drawing:modal').waitFor();
  await choose('sketch-plane','xz');
  await p.locator('#drawing-plane[data-axis-u="X"][data-axis-v="Z"][data-normal="-Y"]').waitFor();
  const wall = [[4,0],[10,0],[10,5],[7,5],[7,20],[4,20]];
  for (const [i,start] of wall.entries()) await line(start,wall[(i+1)%wall.length]);
  await line([0,0],[0,20],true);
  await solved(16);
  await p.locator('#draw-contour[data-code="closed"]').waitFor();

  let freedom = 16;
  async function constrain(kind,a,b,driver) {
    await choose('rule-kind',kind);
    await choose('rule-a',a);
    if (b) await choose('rule-b',b);
    if (driver) await choose('rule-value',driver);
    await click('rule-add');
    freedom -= kind==='fixed' ? 2 : 1;
    await solved(freedom);
  }
  // Fix the two spindle endpoints, the bore base and the outside flange corner.
  for (const point of ['sp7','sp8','sp1','sp3']) await constrain('fixed',point);
  for (let i=1;i<=6;i++) await constrain(i%2 ? 'horizontal' : 'vertical','sl'+i);
  await constrain('distance_v','sp1','sp6','p2');
  await constrain('distance_u','sp7','sp4','p1');
  await p.locator('#draw-contour[data-code="closed"]').waitFor();
  await click('draw-fit');
  await shot?.('bushing-section');
  await click('draw-finish');
  await byId('drawing').waitFor({state:'hidden'});

  await click('add-revolve');
  await choose('profile','sr1');
  await choose('revolve-axis','sl7');
  await choose('direction','positive');
  await fill('dim-angle','360deg');
  await p.locator('.new-solid [role=status]').filter({hasText:/sr1.*\+360°.*\+Z.*sl7/}).waitFor();
  await commit('part-apply');
  const full = await checkpoint('bushing-full-7');

  async function sweep(angle) {
    await click('row-'+full.parameters.root.id);
    await fill('dim-angle',angle+'deg');
    await commit('part-apply');
  }
  await sweep(90);
  await checkpoint('bushing-quarter-7');
  const radius = full.parameters.parameters.find(param => param.symbol==='radius');
  await click('row-'+radius.id);
  await fill('part-text','8mm');
  await commit('part-apply');
  await checkpoint('bushing-quarter-8');
  await sweep(360);
  await checkpoint('bushing-full-8');
  await commit('part-undo');
  await checkpoint('bushing-undo');
  await commit('part-redo');
  return await checkpoint('bushing-redo');
}
