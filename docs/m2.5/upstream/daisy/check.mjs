import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { chromium } from "playwright";

const files = new Set(globSync("**/*.{js,wasm,css}", { cwd: "public" }));
const server = createServer(({ url }, res) => {
  if (url === "/") {
    res.setHeader("Content-Type", "text/html");
    return res.end(`<!doctype html><link rel="stylesheet" href="/style.css">
      <div id="main"></div><script type="module">import init from "/picker.js"; init()</script>`);
  }
  if (!files.has(url.slice(1))) return res.writeHead(404).end();
  const type = { js: "text/javascript", wasm: "application/wasm", css: "text/css" }[url.split(".").at(-1)];
  res.setHeader("Content-Type", type);
  res.end(readFileSync(`public${url}`));
});
const browser = await chromium.launch({ executablePath: process.env.CHROME });
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
try {
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", e => { errors.push(e.message); console.error(e); });
  page.setDefaultTimeout(5000);
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  await page.locator("#persistent").waitFor();
  const key = async name => {
    await page.keyboard.press(name);
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  };
  console.log("Chromium", browser.version(), "view changes commits exits | value | focus");
  assert.equal(await page.locator("#persistent").evaluate(el => getComputedStyle(el).appearance), "base-select");
  for (const mode of ["persistent", "effect", "external"]) {
    await key("Tab");
    const select = await page.locator(`#${mode}`).elementHandle();
    const sample = async (step, output, value, focus = "SELECT") => {
      const state = await select.evaluate(el => [
        el.nextElementSibling.textContent, el.value, document.activeElement.tagName,
        el.contains(document.activeElement), el.selectedIndex, el.options[0].disabled, el.options[0].text,
      ]);
      console.log(mode, step, state[0], "|", state[1] || "View", "|", state[2]);
      assert.deepEqual(state, [output, value, focus, true, ["", "front"].indexOf(value), true, "View"]);
    };
    const picked = mode === "effect" ? "" : "front";
    await sample("Tab", "Free 0 0 0", "");
    await key("ArrowDown");
    await sample("ArrowDown", "Free 0 0 1", "", "OPTION");
    await key("Enter");
    await sample("Enter", "Front 1 1 2", picked);
    await key("F2");
    await sample("F2", "Free 1 1 2", mode === "persistent" ? "front" : "");
    await key("ArrowDown");
    await key("Enter");
    await sample("ArrowDown+Enter", mode === "persistent" ? "Free 1 1 4" : "Front 2 2 4", picked);
  }
  await key("Tab");
  const fixed = page.locator("#fixed");
  const locked = () => fixed.evaluate(el => [
    el.nextElementSibling.textContent, el.value, new FormData(el.form).get("view"), el === document.activeElement,
  ]);
  assert.deepEqual(await locked(), ["Side", "side", "side", true]);
  for (const k of ["ArrowDown", "ArrowUp", "Enter"]) await key(k);
  console.log("fixed model, DOM, form, focused:", await locked());
  assert.deepEqual(await locked(), ["Side", "front", "front", true]);
  await key("Tab");
  assert.deepEqual(await locked(), ["Side", "front", "front", false]);
  await key("Enter");
  await key("Space");
  assert.equal(await page.locator("#presses").textContent(), "2");
  assert.equal(await page.locator("button:focus").textContent(), "Front");
  console.log("Button Enter Space: 2, focused");
  await key("Tab");
  for (let n = 1; n <= 2; n++) {
    if (n === 2) await page.getByRole("button", { name: "Views" }).focus();
    await key("Enter");
    await key("ArrowDown");
    assert.equal(await page.locator('[role="option"]:focus').textContent(), "Front");
    await key("Enter");
    await page.locator('[role="listbox"]').waitFor({ state: "hidden" });
    assert.equal(await page.locator("#picks").textContent(), String(n));
    assert.equal(await page.evaluate(() => document.activeElement.tagName), "BODY");
    console.log("DropdownMenu Enter ArrowDown Enter:", n, "focus BODY");
  }
  for (const cancel of [false, true]) {
    await page.reload();
    const first = page.locator("#persistent");
    await first.waitFor();
    await first.evaluate(el => {
      window.moves = [];
      el.addEventListener("focusout", event => {
        window.moves.push([event.target.tagName, event.relatedTarget?.tagName, el.contains(event.relatedTarget)]);
      });
    });
    const seq = cancel ? ["ArrowDown", "ArrowDown", "Escape"] : ["ArrowDown", "Enter"];
    await key("Tab");
    const exits = [];
    for (const k of [...seq, "Tab"]) {
      await key(k);
      exits.push(await first.evaluate(el => Number(el.nextElementSibling.textContent.split(" ").at(-1))));
    }
    assert.equal(await page.evaluate(() => document.activeElement.id), "effect");
    const result = await first.evaluate(el => el.nextElementSibling.textContent);
    console.log(...seq, "Tab:", result, "exits", exits);
    assert.equal(result, cancel ? "Free 0 0 4" : "Front 1 1 3");
    assert.deepEqual(exits, cancel ? [1, 2, 3, 4] : [1, 2, 3]);
    assert.deepEqual(await page.evaluate(() => window.moves), [
      ["SELECT", "OPTION", true],
      ...(cancel ? [["OPTION", "OPTION", true]] : []),
      ["OPTION", "SELECT", true],
      ["SELECT", "SELECT", false],
    ]);
  }
  await page.reload();
  await page.addStyleTag({ content: "select.select,select.select::picker(select){appearance:auto}" });
  for (const mode of ["persistent", "effect", "external"]) {
    const select = page.locator(`#${mode}`);
    await select.focus();
    for (const k of ["ArrowDown", "ArrowDown", "Tab"]) await key(k);
    const result = await select.evaluate(el => el.nextElementSibling.textContent);
    console.log("auto", mode, "ArrowDown ArrowDown Tab:", result);
    assert.equal(result, mode === "effect" ? "Front 2 2 1" : "Side 2 2 1");
  }
  assert.deepEqual(errors, []);
} finally {
  server.close();
  await browser.close();
}
