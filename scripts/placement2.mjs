import assert from 'node:assert/strict';

// The caller opens the forms demo and owns the browser, theme and screenshots.
export async function placement(page) {
  const form = page.getByRole('form', {name:'Placement', exact:true});
  const field = name => form.getByRole('textbox', {name, exact:true});
  const name = field('Name');
  const x = field('X (mm)'), y = field('Y (mm)'), z = field('Z (mm)');
  const angle = field('Z rotation (°)');
  const apply = form.getByRole('button', {name:'Apply', exact:true});
  const cancel = form.getByRole('button', {name:'Cancel', exact:true});
  const output = page.locator('output[aria-label="Applied placement"]');
  const state = async (dirty, text) => {
    await output.and(page.locator(`[data-dirty="${dirty}"]`)).waitFor();
    assert.equal(await output.innerText(), text);
  };
  const invalid = async (input, raw) => {
    await input.fill(raw);
    await input.and(page.locator('[aria-invalid="true"]')).waitFor();
    assert.equal(await input.inputValue(), raw);
    assert(await apply.isDisabled());
    assert(await input.evaluate(node => {
      const id = node.getAttribute('aria-errormessage');
      const error = document.getElementById(id);
      return node.getAttribute('aria-describedby')?.split(/\s+/).includes(id) &&
        !!error?.innerText.trim() && error.getClientRects().length > 0;
    }), `Missing accessible error for ${raw}`);
  };
  const initial = 'Spacer · (0, 0, 0) mm · 0° about Z';
  await state(false, initial);
  const style = await x.evaluate(node => {
    const {borderRadius, height, borderTopStyle, borderTopColor} = getComputedStyle(node);
    return {borderRadius, height, borderTopStyle, borderTopColor};
  });
  assert(parseFloat(style.borderRadius) > 0 && parseFloat(style.height) >= 28);
  assert.equal(style.borderTopStyle, 'solid');

  await name.press('Tab');
  assert(await x.evaluate(node => document.activeElement === node));
  assert(await x.evaluate(node => {
    const s = getComputedStyle(node);
    return node.matches(':focus-visible') &&
      ((s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) || s.boxShadow !== 'none');
  }), 'Missing visible keyboard focus on X');
  for (const draft of ['', '-', '1e', 'NaN', 'inf', '1e999', '1.']) {
    await invalid(x, draft);
    await state(true, initial);
  }
  // Bypass the disabled button: Dioform must reject the stale typed snapshot.
  await form.evaluate(node => node.requestSubmit());
  await state(true, initial);
  await x.press('Tab');
  assert(await y.evaluate(node => document.activeElement === node));
  assert.equal(await x.inputValue(), '1.');
  await y.press('Shift+Tab');
  await x.press('End');
  await x.pressSequentially('05');
  await apply.and(page.locator(':enabled')).waitFor();
  assert.equal(await x.inputValue(), '1.05');
  await x.pressSequentially('00');
  assert.equal(await x.inputValue(), '1.0500');
  await x.press('ArrowLeft');
  await x.press('0');
  assert.equal(await x.evaluate(e => e.selectionStart), 6);
  assert.equal(await x.inputValue(), '1.05000');
  await x.press('Tab');
  assert.equal(await x.inputValue(), '1.05');
  await x.fill('0');
  await state(false, initial);

  for (const draft of ['   ', 'a'.repeat(65), 'Bad\u007fname']) await invalid(name, draft);
  await name.fill('  Front spacer  ');
  for (const [input, raw] of [[x,'1000.01'], [y,'-1001'], [z,'1001'], [angle,'-360.1']]) {
    await invalid(input, raw);
  }
  await form.evaluate(node => node.requestSubmit());
  await state(true, initial);
  await cancel.press('Space');
  await state(false, initial);
  assert.equal(await name.inputValue(), 'Spacer');
  assert.equal(await form.locator('[aria-invalid="true"]').count(), 0);
  for (const input of [x,y,z,angle]) assert.equal(await input.inputValue(), '0');

  await name.fill('  Front spacer  ');
  await x.fill('1000');
  await y.fill('-1000');
  await z.fill('1.05');
  await angle.fill('-360');
  await apply.and(page.locator(':enabled')).waitFor();
  await angle.press('Enter');
  const changed = 'Front spacer · (1000, -1000, 1.05) mm · -360° about Z';
  await state(false, changed);
  assert.equal(await name.inputValue(), 'Front spacer');
  await invalid(z, '1.');
  await z.press('Escape');
  await state(false, changed);
  assert.equal(await z.inputValue(), '1.05');
  assert(await apply.isDisabled());

  // Leave the example in its original state so a second theme can run in place.
  await name.fill('Spacer');
  for (const input of [x,y,z,angle]) await input.fill('0');
  await apply.click();
  await state(false, initial);
  return {
    style, applied:changed,
    checks:['Accessible labels and errors', 'Partial and non-finite numbers',
      'Forced invalid submissions', 'Fractional typing and focus exit',
      'Name, translation and rotation limits', 'Dirty and clean transitions',
      'Tab, Shift+Tab, Space, Enter and Escape', 'Cancel restores the last applied value'],
  };
}
