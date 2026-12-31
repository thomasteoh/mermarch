// Run with `node crates/wasm/test/columns.mjs MERMARCH [FILE...]`.
// The interactive page follows columns with code of its own, so this compares
// it with `mermarch trace`, both ways, for every column of every example.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { promisify } from "node:util";

const [, , bin, ...given] = process.argv;
const run = promisify(execFile);
const call = async (...args) => (await run(bin, args, { maxBuffer: 1 << 28 })).stdout;
const viewer = readFileSync(new URL("../../render/src/viewer.html", import.meta.url), "utf8");
const cut = (from, to) => viewer.slice(viewer.indexOf(from), viewer.indexOf(to));
const { columns, numbers } = new Function(`${cut("  function columns(", "  // End of columns.")}
${cut("  function numbers(", '  var pieces = data.parts')} return { columns, numbers };`)();

const dir = mkdtempSync(`${tmpdir()}/columns-`);
// Shapes the examples don't have: loops, groups, whole tables, a column made
// from its neighbour, lines both ways, and a random tangle.
let seed = 7;
const roll = (n) => { seed = (seed * 48271) % 2147483647; return seed % n; };
for (let f = 0; f < 12; f += 1) {
  const n = 5 + roll(5), out = [], names = [...Array(n).keys()].map((i) => (i % 3 === 0 ? `g.t${i}` : `t${i}`));
  const table = (i) => {
    if (i % 5 === 4) return `t${i} = pipeline "P${i}"\n`;
    const col = (k) => {
      const j = roll(n), whole = j % 5 === 4 ? "" : `.c${roll(3)}`;
      const from = roll(3) === 0 ? "" : roll(6) === 0 ? "from none" : j === i && whole === `.c${k}` ? "" : `from ${names[j]}${j === i && !whole ? ".c0" : whole}`;
      return `  c${k}: int${from && !(j === i && k === 0) ? ` { ${from} }` : ""}\n`;
    };
    return `t${i} = dataset "T${i}" {\n${[0, 1, 2].map(col).join("")}}\n`;
  };
  const body = names.map((_, i) => table(i));
  out.push(`g = group "G" {\n${body.filter((_, i) => i % 3 === 0).join("")}}\n`, ...body.filter((_, i) => i % 3 !== 0));
  for (let e = 0; e < n + 2; e += 1) {
    const a = roll(n), b = roll(n);
    if (a !== b) out.push(`${roll(8) === 0 && b % 3 !== 0 ? "g" : names[a]} ${["-[data]->", "-[reads]->", "<-[data]->"][roll(5) % 3]} ${names[b]}\n`);
  }
  out.push(`total = metric "Total" { formula "sum(c1)" }\nt1 -[data]-> total\n`);
  writeFileSync(`${dir}/${f}.mermarch`, out.join(""));
}
const examples = new URL("../../../../examples/", import.meta.url).pathname;
const list = given.length ? given : [...readdirSync(examples).filter((f) => f.endsWith(".mermarch")).map((f) => examples + f), ...readdirSync(dir).map((f) => `${dir}/${f}`)];

let count = 0, bad = 0;
const jobs = [];
for (const file of list) {
  let html;
  try { html = await call("render", file, "--format", "html"); } catch (e) { assert.ok(!file.startsWith(dir), `${file}: ${e.stderr}`); continue; }
  const data = JSON.parse(html.match(/<script type="application\/json" id="data">(.*?)<\/script>/s)[1]);
  const w = data.worlds[0], els = w.elements;
  if (!w.flow) continue;
  const page = columns(els, numbers(w.flow.links, 3), numbers(w.flow.told ?? "", 3), (w.flow.made ?? []).map((n) => [n, w.links[n].from, w.links[n].to]));
  els.forEach((e, i) => (e.fields ?? []).forEach((f, k) => [true, false].forEach((up) => jobs.push(async () => {
    const said = JSON.parse(await call("trace", file, `${e.id}."${f.name}"`, up ? "up" : "down", "--json"));
    const want = said.found.map((x) => [x.id, x.coarse ?? false, [...(x.columns ?? [])].sort(), [...(x.maybe ?? [])].sort()]).sort();
    const t = page.trace(i, k, up);
    const have = [...t.found].map(([n, x]) => {
      const names = (l) => l.map((c) => els[n].fields[c].name).sort();
      return [els[n].id, !x.sure, names(x.sure ? x.columns : x.maybe), names(x.sure ? x.maybe : [])];
    }).sort();
    count += 1;
    if (JSON.stringify(have) !== JSON.stringify(want)) { bad += 1; if (bad < 4) console.error(file, `${e.id}.${f.name}`, up ? "up" : "down", "\npage ", JSON.stringify(have), "\ntrace", JSON.stringify(want)); }
  }))));
}
await Promise.all([...Array(4)].map(async () => { while (jobs.length) await jobs.pop()(); }));
if (!bad) rmSync(dir, { recursive: true }); else console.error(dir);
assert.ok(count > 100, `only ${count} columns`);
assert.equal(bad, 0, `${bad} of ${count} traces differ`);
console.log(`the page follows ${count / 2} columns both ways as \`mermarch trace\` does`);
