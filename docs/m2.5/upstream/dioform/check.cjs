const assert = require("node:assert/strict");
const { chromium } = require("playwright");

async function run(browser) {
  const page = await browser.newPage();
  page.on("pageerror", console.error);
  await page.route("**/*", route => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/") return route.fulfill({
      contentType: "text/html",
      body: `<div id="main"></div><script type="module">import init from "/point.js"; await init()</script>`,
    });
    if (path === "/point.js" || path === "/point_bg.wasm" || path.startsWith("/snippets/")) {
      return route.fulfill({ path: `web${path}` });
    }
    return route.abort();
  });
  await page.goto("http://localhost/");
  const input = page.locator("input");
  await input.waitFor();
  console.log(browser.version(), "event text/start/end -> DOM text/start/end, binding|typed|errors|ready, pending");
  await input.evaluate(el => el.addEventListener("input", () => {
    window.before = [el.value, el.selectionStart, el.selectionEnd];
  }, true));
  async function sample(step) {
    const row = await input.evaluate(async el => {
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      const before = window.before;
      window.before = null;
      return [before, [el.value, el.selectionStart, el.selectionEnd],
        document.querySelector("#state").textContent, document.querySelector("#pending").textContent];
    });
    console.log(step, JSON.stringify(row));
    return row;
  }
  assert.equal((await sample("initial"))[3], "false");
  await input.fill("-");
  assert.equal((await sample("pristine -"))[3], "true");
  await input.blur();
  await sample("blur");
  await input.fill("0.00");
  assert.equal((await sample("repair"))[3], "false");
  await input.blur();
  assert.equal((await sample("blur"))[2], "0|0|0|true");
  await input.focus();
  await input.selectText();
  for (const [key, expected] of [["1", "1"], [".", "1"], ["0", "10"], ["5", "105"]]) {
    await input.press(key);
    const [, dom, state] = await sample(`key ${key}`);
    assert.deepEqual(dom, [expected, expected.length, expected.length]);
    assert.equal(state, `${expected}|${expected}|0|true`);
  }
  await input.fill("1.0");
  await sample("fill");
  await input.press("5");
  assert.equal((await sample("key 5"))[2], "15|15|0|true");
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.evaluate(() => navigator.clipboard.writeText("1.05"));
  await input.selectText();
  await input.press("Control+v");
  assert.equal((await sample("paste"))[2], "1.05|1.05|0|true");
  for (const text of ["1.", "1.0", "1.05", "-1.", "-1.0", "-1.05", "1e", ""]) {
    await input.fill(text);
    const [before, dom, state] = await sample("fill");
    const expected = text === "1e" || text === "" ? text : String(Number(text));
    assert.deepEqual(before, [text, text.length, text.length]);
    assert.deepEqual(dom, [expected, expected.length, expected.length]);
    await input.blur();
    assert.equal((await sample("blur"))[2], state);
  }
  for (const name of ["Reset", "Replace", "Reinitialize"]) {
    for (const text of ["1.0", "-"]) {
      await page.getByText("Reset", { exact: true }).click();
      await input.fill(text);
      assert.equal((await sample("fill"))[3], "true");
      // Programmatic click leaves focus in the field.
      await page.getByText(name, { exact: true }).evaluate(button => button.click());
      assert.equal((await sample(name))[3], String(name === "Replace"));
    }
  }
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROME });
  try { await run(browser); } finally { await browser.close(); }
})();
