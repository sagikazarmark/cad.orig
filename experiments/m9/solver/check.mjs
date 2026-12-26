import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";

const plate = (w, h = 50) => [0, 0, w, 0, w, h, 0, h];
const empty = Array(8).fill(0);
const invalid = [3, -1, 0, 0, -1, ...empty];
const cases = [
  [0, 80, [0, 0, 0, 0, 0, ...plate(80)]],
  [0, 100, [0, 0, 0, 0, 0, ...plate(100)]],
  [1, 80, [0, 3, 0, 0, 0, 68, 15, 4, 0, 0, 0, 0, 0]],
  [2, 80, [1, 0, 256, 0, 0, ...plate(80)]],
  [3, 80, [2, -1, 256, 64 + 512, 1, ...empty]],
  [4, 100, [2, -1, 0, 16 + 32 + 64 + 256, 1, ...empty]],
  [5, 80, [0, 1, 0, 0, 0, ...plate(80, 47)]],
  [0, 83.125, [0, 0, 0, 0, 0, ...plate(83.125)]],
  [0, 0, invalid],
  [0, -80, invalid],
  [0, 1001, invalid],
  [0, NaN, invalid],
  [0, Infinity, invalid],
  [6, 80, [0, 0, 0, 0, 0, 68, 15, 4, 0, 0, 0, 0, 0]],
  [6, 100, [0, 0, 0, 0, 0, 88, 15, 4, 0, 0, 0, 0, 0]],
  [7, 100, [1, 0, 8, 0, 0, 88, 15, 4, 0, 0, 0, 0, 0]],
  [8, 80, invalid],
  [0, 0.1, [0, 0, 0, 0, 0, ...plate(0.1)]],
  [0, 76.34, [0, 0, 0, 0, 0, ...plate(76.34)]],
  [0, 1000, [0, 0, 0, 0, 0, ...plate(1000)]],
  [0, 80, [0, 0, 0, 0, 0, ...plate(80)]],
];

function measureWasm(probe) {
  const samples = [];
  for (let batch = 0; batch < 111; ++batch) {
    let sum = 0;
    const start = process.hrtime.bigint();
    for (let i = 0; i < 1000; ++i) {
      sum += probe(0, i % 2 === 0 ? 80 : 100, 9);
    }
    const elapsed = Number(process.hrtime.bigint() - start);
    assert.equal(sum, 90000);
    if (batch >= 10) samples.push(elapsed / 1000);
  }
  return samples;
}

function summarize(file, samples) {
  assert.equal(samples.length, 101);
  assert.ok(samples.every(x => Number.isFinite(x) && x >= 0));
  samples.sort((a, b) => a - b);
  return { bytes: statSync(file).size, median_ns: samples[50], p95_ns: samples[95] };
}

for (const name of ["propagation", "elimination"]) {
  const file = resolve(process.argv[2], name);
  const args = cases.flatMap(([kind, width]) => [String(kind), String(width)]);
  const native = execFileSync(file, args, { encoding: "utf8" })
    .trim().split("\n").map(line => JSON.parse(line));
  const times = native.pop();
  assert.equal(native.length, cases.length);
  const { instance } = await WebAssembly.instantiate(readFileSync(file + ".wasm"), {});
  const { probe } = instance.exports;
  for (const [i, [kind, width, expected]] of cases.entries()) {
    if (width === 0.1 || width === 76.34) {
      assert.deepEqual(native[i].slice(0,4), expected.slice(0,4));
      for (let j=4; j<expected.length; j++)
        assert.ok(Math.abs(native[i][j]-expected[j]) <= 1e-7);
    } else {
      assert.deepEqual(native[i], expected, `${name} native ${kind},${width}`);
    }
    for (let replay = 0; replay <= 32; ++replay) {
      const actual = expected.map((_, field) => probe(kind, width, field));
      assert.deepEqual(actual, native[i], `${name} wasm ${kind},${width} replay ${replay}`);
    }
  }
  console.log(JSON.stringify({
    name,
    native: summarize(file, times),
    wasm: summarize(file + ".wasm", measureWasm(probe)),
    checks: cases.map(([kind, width], i) => [kind, String(width), native[i]]),
  }));
}
