import assert from "node:assert/strict";
import { chromium } from "playwright";

const [mode, app, output] = process.argv.slice(2);
const upgraded = mode === "new";
const browser = await chromium.launch({ executablePath: process.env.CHROME });
const page = await browser.newPage({ viewport: { width: 900, height: 500 } });
const errors = [];
page.on("pageerror", e => { errors.push(e.message); console.error(e); });
page.setDefaultTimeout(8000);
const $ = selector => page.locator(selector);
const button = name => page.getByRole("button", { name, exact: true });
const settle = () => page.evaluate(() => new Promise(resolve =>
  requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
const shot = name => $("#main").screenshot({ path: `${output}/${mode}-${name}.png` });

async function point() {
  const field = $("input");
  await field.waitFor();
  await field.evaluate(el => el.addEventListener("input", () => {
    window.before = [el.value, el.selectionStart, el.selectionEnd];
  }, true));
  async function check(step, text, typed, errors = 0, dirty = typed !== "0", caret = text.length) {
    await settle();
    const row = await field.evaluate(el => {
      const event = window.before;
      window.before = null;
      const get = id => document.getElementById(id).textContent;
      return { event, dom: [el.value, el.selectionStart, el.selectionEnd], state: get("state"),
        dirty: get("dirty"), pending: get("pending"), exportDisabled: document.getElementById("export").disabled };
    });
    console.log(step, JSON.stringify(row));
    assert.deepEqual(row.dom, [text, caret, caret]);
    assert.equal(row.state, `${text}|${typed}|${errors}|${!errors}`);
    assert.equal(row.dirty, String(dirty));
    assert.equal(row.pending, String(dirty || !!errors));
    assert.equal(row.exportDisabled, dirty || !!errors);
  }
  const focusedClick = name => button(name).evaluate(el => el.click());
  await field.fill("-");
  await check("pristine -", "-", "0", 1);
  await focusedClick("Attempt");
  await settle();
  const result = await $("#result").textContent();
  console.log(result);
  assert.equal(result, "valid=true, blocker=Some(ParseErrors), attempts=2");
  await shot("blocked");
  await field.blur();
  await check("blur", "-", "0", 1);
  await field.fill("0.00");
  await check("repair", upgraded ? "0.00" : "0", "0");
  await field.blur();
  await check("blur", "0", "0");
  await field.focus();
  await field.selectText();
  for (const [key, old, current] of [["1","1","1"], [".","1","1."], ["0","10","1.0"], ["5","105","1.05"]]) {
    await field.press(key);
    const value = upgraded ? current : old;
    await check(`key ${key}`, value, String(Number(value)));
    if (key === "0") await shot("decimal");
  }
  for (const raw of ["1.", "1.0", "1.05", "-1.", "-1.0", "-1.05", "1e", ""]) {
    await field.fill(raw);
    const bad = raw === "1e" || raw === "";
    const typed = bad ? "-1.05" : String(Number(raw));
    await check(`fill ${raw}`, upgraded || bad ? raw : typed, typed, +bad);
    await field.blur();
    await check("blur", bad ? raw : typed, typed, +bad);
  }
  await field.fill("1.05");
  await field.press("ArrowLeft");
  await field.press("0");
  await check("insert before final digit", "1.005", "1.005", 0, true, 4);
  for (const name of ["Escape", "Reset", "Replace", "Equal", "Reinitialize"]) {
    for (const raw of ["1.0", "-"]) {
      await button("Reset").click();
      await field.fill(raw);
      await settle();
      const start = await $("#state").textContent();
      if (name === "Escape") await field.press(name);
      else await focusedClick(name);
      const expected = { Escape: "0", Reset: "0", Replace: "7.5",
        Equal: raw === "-" ? "0" : "1", Reinitialize: "2.5" }[name];
      await check(`${start} → ${name}`, expected, expected, 0,
        name === "Replace" || (name === "Equal" && raw !== "-"));
      assert(await field.evaluate(el => el === document.activeElement));
    }
  }
}

async function schema() {
  const rows = $("form input");
  await rows.first().waitFor();
  async function sample(step, data, valid, blocking, visible = 0) {
    await settle();
    const state = JSON.parse(await $("#live").textContent());
    const count = Number(await $("#visible").textContent());
    console.log(step, JSON.stringify(state), "visible validation", count);
    assert.deepEqual(state.data.samples, data);
    assert.equal(count, visible);
    if (upgraded) {
      assert.equal(state.valid, valid);
      assert.equal(state.blocking, blocking);
    }
    return state.edits;
  }
  await sample("initial", [5,8], true, false);
  await rows.first().fill("5.");
  const edits = await sample("draft", [5,8], true, true);
  const identity = edits[0][0];
  assert.deepEqual(edits, [[identity, "/samples/0", "5."]]);
  await $("[data-move-item-down]").first().evaluate(el => el.click());
  assert.deepEqual(await sample("move", [8,5], true, true), [[identity, "/samples/1", "5."]]);
  assert.equal(await rows.nth(1).inputValue(), "5.");
  await shot("move");
  await rows.nth(1).fill("5.25");
  assert.deepEqual(await sample("repair", [8,5.25], true, false), []);
  // The adapter focused a move button, blurring the moved input. Use the untouched row.
  await rows.first().fill("-1");
  assert.deepEqual(await sample("minimum", [-1,5.25], false, true), []);
  await rows.first().blur();
  await sample("blur", [-1,5.25], false, true, 1);
  for (const name of ["Reset", "Blocking", "Advisory"]) {
    await button(name).click();
    await sample(name, [5,8], true, name === "Blocking");
  }
  await button("Ordinary object").click();
  const group = $(upgraded ? "fieldset.custom" : "fieldset[data-schemaform-fixed-object]");
  const action = kind => group.locator(`${upgraded ? "legend" : ".schemaform-presence-actions"} > [data-${kind}]`).first();
  const verify = async (step, expected) => {
    await settle();
    const data = await $("#data").textContent();
    const actions = await group.locator(upgraded ? "legend button" : ":scope > .schemaform-presence-actions button").allTextContents();
    console.log(step, data, actions);
    assert.deepEqual(JSON.parse(data), expected);
  };
  await verify("optional", {});
  await action("materialize").click();
  await verify("add", { options: {} });
  const amount = group.getByLabel("Amount", { exact: true });
  await amount.fill("3");
  await verify("edit", { options: { n: 3 } });
  assert.equal(await group.locator(".fields input").count(), upgraded ? 1 : 0);
  await shot("group");
  await action("remove-value").click();
  await verify("remove", {});
  await button("Load null").click();
  await verify("incompatible", { options: null });
  await action("replace-value").click();
  await verify("replace", { options: {} });
  await amount.fill("3.");
  await settle();
  await $("[data-finding-summary] button").click();
  await settle();
  assert(await amount.evaluate(el => el === document.activeElement));
  assert.equal(await amount.getAttribute("aria-invalid"), "true");
  console.log("summary focused Amount; incomplete edit", await amount.inputValue());
  await amount.fill("3");
  await settle();
  await button("Read only").click();
  await settle();
  assert.equal(await group.locator("button").count(), 0);
  console.log("read only: no actions");
  await button("Nullable object").click();
  if (!upgraded) {
    const message = await $("#compile").textContent();
    console.log("strict nullable", message);
    assert.match(message, /validation.type.ambiguous/);
    return;
  }
  for (const [kind, expected] of [["absent", {}], ["set-null", { options:null }],
    ["materialize", { options:{} }], ["populate", { options:{ n:3 } }]]) {
    if (kind === "populate") await amount.fill("3");
    else if (kind !== "absent") await action(kind).click();
    await verify(kind, expected);
    await $('form button[type="submit"]').click();
    await settle();
    assert.deepEqual(JSON.parse(await $("#saved").textContent()), expected);
    await action(kind === "absent" ? "materialize" : "remove-value").click();
    await settle();
    assert.notDeepEqual(JSON.parse(await $("#data").textContent()), expected);
    await button("Reload JSON").click();
    await verify("reload", expected);
    if (kind === "set-null") await shot("null");
  }
}

try {
  console.log(mode, app, "Chromium", browser.version());
  await page.route("**/*", route => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/") return route.fulfill({ contentType: "text/html",
      body: `<!doctype html><meta charset="utf-8"><style>
        #main{font:16px sans-serif;padding:16px} pre{white-space:pre-wrap}
      </style><div id="main"></div><script type="module">import init from "/${app}.js"; await init()</script>` });
    if (path.endsWith(".js") || path.endsWith(".wasm")) return route.fulfill({ path: `web${path}` });
    return route.abort();
  });
  await page.goto("http://localhost/");
  if (app === "draft") await point();
  else await schema();
  assert.deepEqual(errors, []);
} catch (error) {
  console.error(await $("#main").innerText());
  throw error;
} finally {
  await browser.close();
}
