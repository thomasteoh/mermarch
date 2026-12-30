// Run with `node crates/wasm/test/node.mjs`, after `build.sh` and `cargo build`.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { load } from "../js/mermarch.js";
import { files, sources } from "./sources.mjs";

const native = process.env.MERMARCH ?? new URL("../../../target/debug/mermarch", import.meta.url).pathname;
const wasm = readFileSync(new URL("../js/mermarch.wasm", import.meta.url));
const { draw, check, model, mermaid } = await load();

// The same bytes as the command line, for every example and view.
const dir = mkdtempSync(`${tmpdir()}/mermarch-`);
try {
  cpSync(new URL("../../../../examples", import.meta.url), dir, { recursive: true });
  for (const { name, view, source } of sources) {
    // A file has the last word over what it includes, so this changes the view.
    const file = view ? `as-${view}-${name}` : name;
    writeFileSync(`${dir}/${name}`, source);
    if (view) writeFileSync(`${dir}/${file}`, `include "${name}"\nview ${view}\n`);
    const run = (...more) => execFileSync(native, [more[0], file, ...more.slice(1)], { cwd: dir, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] });
    const got = draw(source, { files, view, name });
    assert.ok(got.svg, `${name} ${view}: ${JSON.stringify(got.problems)}`);
    assert.ok(got.svg === run("render"), `${name} as ${view} differs from the command line`);
    assert.ok(mermaid(source, { files, view, name }).text === run("render", "--format", "mermaid"), `${name} as ${view} differs in Mermaid`);
    if (!view) assert.deepEqual(model(source, { files, name }).model, JSON.parse(run("model")));
    assert.deepEqual(check(source, { files, view, name }).problems, got.problems);
    writeFileSync(`${dir}/${name}`, files[name]);
  }
} finally {
  rmSync(dir, { recursive: true });
}
console.log(`${sources.length} drawings are the same as the command line's`);

// Files, themes and pictures come from the caller.
const square = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 10"><path d="M0 0h30v10Z"/></svg>';
let d = draw('include "a/b.mermarch"\nc = app "C" { icon "acme/box" }\n', {
  theme: "own.mermarch",
  files: { "a/b.mermarch": 'x = app "X" { picture "y.svg"; alt "Y" }', "./a/y.svg": new TextEncoder().encode(square), "acme/box.svg": square, "own.mermarch": 'paper "#FFEEDD"\n' },
});
assert.deepEqual(d.problems, []);
assert.equal(d.svg.match(/<image /g).length, 2);
assert.ok(d.svg.includes('fill="#FFEEDD"') && d.width > 0 && d.height > 0);

// Mistakes are problems, never exceptions.
d = draw('a = app "A"\nb = ap "B"\n');
assert.ok(!d.svg && d.problems[0].code === "E209" && d.problems[0].suggest === "app" && d.problems[0].at.line === 2);
assert.equal(draw('a = app "A"', { view: "mpa" }).problems[0].code, "E205");
const words = 'title "T"\ncaption "Under it"\na = app "A"';
assert.ok(!draw(words).svg.includes("Under it"));
assert.ok(draw(words, { standalone: true }).svg.includes("Under it"));
d = draw('a = app "A"', { view: "board" }).problems[0];
assert.ok(d.code === "E214" && d.at.line === 0, "no line points past the end of the source");
assert.ok(draw('a = app "A"', { theme: "nope.mermarch" }).problems[0].severity === "error");
assert.ok(!check('a = app "A"').svg && draw("").problems.length === 1);
assert.throws(() => draw("a = app", { files: { "x.svg": 3 } }), /`x.svg` should be text/);
for (const bad of ["a = group \"A\" {\n".repeat(20_000), "\0\u{ffff}\ud800", "let x = [".repeat(5000), "for i in 1..9 {".repeat(3000)]) {
  const p = draw(bad).problems;
  assert.ok(p.length && !p.some((x) => x.code === "E499"), JSON.stringify(p[0]));
}

// A module that stops is started again, and says why.
const Real = WebAssembly.instantiate;
let broken = 0;
WebAssembly.instantiate = async (...a) => {
  const i = await Real(...a);
  // Asking for more than there is makes the real module panic.
  return { exports: { ...i.exports, run: () => i.exports.run(((broken += 1), 0xffff_fff0)) } };
};
const weak = await load(wasm);
WebAssembly.instantiate = Real;
const stopped = weak.draw('a = app "A"');
assert.ok(broken === 1 && stopped.problems[0].code === "E499" && stopped.problems[0].detail.startsWith("panicked at"), JSON.stringify(stopped));
assert.equal(weak.draw('a = app "A"').svg, draw('a = app "A"').svg);

// Time and memory after many drawings.
const company = files["company.mermarch"].toString();
const times = Array.from({ length: 300 }, () => {
  const t = performance.now();
  draw(company, { files });
  return performance.now() - t;
}).sort((a, b) => a - b);
console.log(`company takes ${times[150].toFixed(1)} ms, and the module is ${(wasm.length / 1e6).toFixed(1)} MB`);
