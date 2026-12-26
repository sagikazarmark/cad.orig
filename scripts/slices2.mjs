import assert from 'node:assert/strict';
import {mkdir, writeFile} from 'node:fs/promises';
import {serve, session} from './browser05.mjs';
import {placement} from './placement2.mjs';

const dir=process.env.RESULTS||'out/slices2';
await mkdir(dir,{recursive:true});
const server=await serve(process.env.DIST), {browser,page,errors}=await session({noGpu:true});
const report={browser:browser.version(),errors};
try {
  await page.goto(server.root+'/forms/?washer');
  const bore=page.getByLabel('Bore (mm)',{exact:true});
  const button=name=>page.getByRole('button',{name,exact:true});
  const valid=async ok=>page.locator(`output[data-valid=${ok}]`).waitFor();
  await valid(true);
  const initial=JSON.parse(await page.locator('pre').innerText());
  assert.equal(initial.model,'washer');
  for (const theme of ['light','dark']) {
    if(theme==='dark') await button('Switch theme').press('Enter');
    const root=page.locator(`main[data-theme=${theme}]`);
    await root.waitFor();
    report[theme]=await root.evaluate(node=>({
      background:getComputedStyle(node).backgroundColor,
      fields:[...node.querySelectorAll('input,button')].map(e=>{
        const s=getComputedStyle(e);
        return {height:s.height,radius:s.borderRadius,border:s.borderTopStyle};
      })
    }));
    assert(report[theme].fields.every(s=>parseFloat(s.height)>=28 && parseFloat(s.radius)>0 && s.border==='solid'));
    await page.screenshot({path:`${dir}/${theme}.png`,animations:'disabled'});
  }
  assert.notEqual(report.light.background,report.dark.background);
  for (const text of ['-','5.','11']) {
    await bore.fill(text);
    await valid(false);
    assert.equal(await bore.inputValue(),text);
  }
  await page.getByText('Leave at least 1 mm of radial wall.',{exact:true}).first().waitFor();
  await bore.fill('4.10');
  await valid(true);
  const design=JSON.parse(await page.locator('pre').innerText());
  assert.equal(design.parameters.bore,4.1);
  await writeFile(`${dir}/design.json`,JSON.stringify(design,null,2)+'\n');
  await button('Reset').press('Enter');
  await page.waitForFunction(()=>JSON.parse(document.querySelector('pre').textContent).parameters.bore===5.4);
  assert.deepEqual(JSON.parse(await page.locator('pre').innerText()),initial);
  report.placement=await placement(page);
  assert.equal(page.workers().length,0);
  assert.equal(await page.locator('canvas').count(),0);
  assert.deepEqual(errors,[]);
  report.pass=true;
  console.log('Washer and placement PASS');
} catch(e) {
  console.error(errors,await page.locator('body').innerText());
  throw e;
} finally {
  await writeFile(`${dir}/slices.json`,JSON.stringify(report,null,2)+'\n');
  await browser.close(); server.close();
}
