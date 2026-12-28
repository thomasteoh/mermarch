// Run with `node crates/wasm/test/browser.mjs PLAYWRIGHT CHROMIUM [PICTURES]`.
// It draws everything in Chromium, compares that with Node, and uses the
// sample. PICTURES is a folder for screenshots.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { extname, normalize } from "node:path";
import { load } from "../js/mermarch.js";
import { files, sources } from "./sources.mjs";

const [, , playwright, executablePath, shots] = process.argv;
const { chromium } = createRequire(import.meta.url)(playwright);
const root = new URL("..", import.meta.url).pathname;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
const server = createServer((q, r) => {
  try {
    const path = normalize(new URL(q.url, "http://x").pathname);
    const data = readFileSync(root + path);
    r.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" }).end(data);
  } catch {
    r.writeHead(404).end();
  }
}).listen(0, "127.0.0.1");
await new Promise((r) => server.once("listening", r));
const site = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({ executablePath });
try {
  const page = await browser.newPage({ viewport: { width: 1360, height: 820 } });
  const [bad, asked] = [[], []];
  page.on("console", (m) => m.type() === "error" && bad.push(m.text()));
  page.on("pageerror", (e) => bad.push(String(e)));
  page.on("request", (r) => asked.push(r.url()));
  const shot = (name) => shots && page.screenshot({ path: `${shots}/${name}.png` });

  await page.goto(`${site}/sample/index.html`);
  await page.waitForSelector("#drawing svg");
  await shot("sample");
  assert.equal(await page.textContent("#state"), "No problems");
  assert.equal(await page.evaluate(async () => (await Promise.all([...document.fonts].map((f) => f.load()))).length > 0), true);

  // It redraws while typing, and keeps the last good drawing.
  await page.locator("#source").press("Control+End");
  await page.keyboard.type('spare = ap "Spare"');
  // A slow machine also draws the half-typed `a`, so wait for the whole word.
  await page.waitForFunction(() => document.getElementById("problems").textContent.includes("there's no kind called `ap`, did you mean `app`?"));
  await page.waitForSelector("#drawing.old");
  await shot("mistake");
  await page.click("#problems button");
  assert.match(await page.evaluate(() => { const s = document.getElementById("source"); return s.value.slice(0, s.selectionStart).split("\n").pop() + "|" + s.value.slice(s.selectionStart, s.selectionEnd); }), /^\|?spare/);
  await page.locator("#source").press("Control+End");
  for (let i = 0; i < 'ap "Spare"'.length; i += 1) await page.keyboard.press("Backspace");
  await page.keyboard.type('app "Spare <b>&"');
  await page.waitForSelector('#drawing:not(.old) [data-id="spare"]');
  await page.selectOption("#view", "layers");
  await page.selectOption("#theme", "dark");
  await page.waitForFunction(() => document.querySelector("#drawing svg").textContent.includes("What does the work"));
  await shot("layers");

  // A link carries the source.
  await page.click("#link");
  const shared = await page.evaluate(() => [location.href, document.getElementById("source").value]);
  await page.goto("about:blank");
  await page.goto(shared[0]);
  await page.waitForSelector('#drawing [data-id="spare"]');
  assert.equal(await page.inputValue("#source"), shared[1]);
  for (const what of ["view", "theme"]) {
    for (const v of await page.$$eval(`#${what} option`, (o) => o.map((x) => x.value))) {
      await page.selectOption(`#${what}`, v);
      await page.waitForSelector("#drawing:not(.old) svg");
      assert.ok(!/error/.test(await page.textContent("#state")), `${what} ${v}`);
    }
  }

  // The same bytes as Node, which are the same as the command line's.
  const node = await load();
  const text = Object.fromEntries(Object.entries(files).map(([n, d]) => [n, d.toString("latin1")]));
  const drawn = await page.evaluate(async ({ sources, text }) => {
    const { load } = await import("/js/mermarch.js");
    const m = await load();
    const files = Object.fromEntries(Object.entries(text).map(([n, d]) => [n, Uint8Array.from(d, (c) => c.charCodeAt(0))]));
    return sources.map((s) => m.draw(s.source, { files, view: s.view, name: s.name }).svg);
  }, { sources, text });
  sources.forEach((s, i) => assert.ok(drawn[i] && drawn[i] === node.draw(s.source, { files, view: s.view, name: s.name }).svg, `${s.name} as ${s.view} differs`));

  assert.deepEqual(bad, []);
  assert.deepEqual(asked.filter((u) => !u.startsWith(site) && !u.startsWith("data:")), []);
  console.log(`${sources.length} drawings are the same in ${await browser.version()} and Node, and the sample works`);
} finally {
  await browser.close();
  server.close();
}
