// Run with `node crates/wasm/test/embed.mjs PLAYWRIGHT [CHROMIUM] [PICTURES]`.
// It puts drawings in another site's page, from a different address, the way
// people would.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { extname } from "node:path";

const [, , playwright, executablePath, shots] = process.argv;
const { chromium } = createRequire(import.meta.url)(playwright);
const types = { ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html", ".svg": "image/svg+xml" };
async function serve(find) {
  const s = createServer((q, r) => {
    const path = new URL(q.url, "http://x").pathname;
    const data = find(path);
    // GitHub Pages sends the same header.
    if (data === undefined) r.writeHead(404).end();
    else r.writeHead(200, { "content-type": types[extname(path)] ?? "text/plain", "access-control-allow-origin": "*" }).end(data);
  }).listen(0, "127.0.0.1");
  await new Promise((ok) => s.once("listening", ok));
  return [s, `http://127.0.0.1:${s.address().port}`];
}
const [host, from] = await serve((p) => (/^\/js\/[\w.]+$/.test(p) ? readFileSync(new URL(`..${p}`, import.meta.url)) : undefined));

const square = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 10"><path d="M0 0h30v10Z"/></svg>';
const files = {
  "/docs/index.html": `<!doctype html><meta charset="utf-8"><style>text{fill:red!important;font-size:40px!important}</style>
    <script type="module" src="${from}/js/embed.js"></script>
    <pre class="mermarch">
      direction right
      shop = app "Shop &lt;b&gt;"
      shop -> orders
    </pre>
    <pre id="md"><code class="language-mermarch">quiz = app "Quiz jazz"</code></pre>
    <mermarch-diagram id="file" src="../design/main.mermarch" view="layers" alt="How it fits"></mermarch-diagram>
    <mermarch-diagram id="live" interactive style="height:420px">a = app "Alpha"
b = database "Beta"
a -> b</mermarch-diagram>
    <mermarch-diagram id="bad">a = ap "A"</mermarch-diagram>
    <mermarch-diagram id="odd">b = app "\\\\evil.example\\a.svg" # "\\\\evil.example\\b.svg" "%2e%2e/design/parts/y.svg" "..\t/design/parts/y.svg" "//evil.example/c.svg"</mermarch-diagram>
    <mermarch-diagram id="gone" src="nope.mermarch"></mermarch-diagram>
    <div style="height:4000px"></div>
    <mermarch-diagram id="far">z = app "Far"</mermarch-diagram>`,
  "/design/main.mermarch": 'include "parts/one.mermarch"\nc = app "C" { icon "acme/box" }\nx -> c\n',
  "/design/parts/one.mermarch": 'x = app "X" { picture "y.svg"; alt "Y" }',
  "/design/parts/y.svg": square,
  "/design/acme/box.svg": square,
};
const [site, home] = await serve((p) => files[p]);

const browser = await chromium.launch(executablePath ? { executablePath } : {});
try {
  const page = await browser.newPage({ viewport: { width: 1000, height: 2400 } });
  const bad = [];
  page.on("pageerror", (e) => bad.push(String(e)));
  const asked = [];
  page.on("request", (r) => asked.push(r.url()));
  await page.goto(`${home}/docs/index.html`);
  const inside = (sel) => page.waitForFunction((s) => document.querySelector(s)?.shadowRoot?.querySelector("svg, iframe, .wrong"), sel);
  const first = "mermarch-diagram";
  for (const s of [first, "#file", "#live", "#bad", "#odd", "#gone"]) await inside(s);
  // A picture's name can't send a request to another site.
  assert.deepEqual(asked.filter((u) => u.includes("//evil") || u.includes("%2e") || (!u.startsWith(home) && !u.startsWith(from) && /^http/.test(u))), []);
  const read = (sel) => page.evaluate((s) => document.querySelector(s).shadowRoot.lastElementChild.textContent, sel);
  assert.match(await read(first), /Shop <b>/);
  assert.equal(await page.locator("mermarch-diagram").count(), 8, "the block and the Markdown fence became elements");
  assert.match(await read("#bad"), /^Line 1: there's no kind called `ap`, did you mean `app`\?/);
  assert.match(await read("#gone"), /can't load \/docs\/nope\.mermarch, the server said 404/);
  // What the source names came from beside it, and the page's styles stayed out.
  assert.equal(await page.evaluate(() => document.querySelector("#file").shadowRoot.querySelectorAll("image").length), 2);
  assert.equal(await page.evaluate(() => document.querySelector("#file").shadowRoot.querySelector("svg").getAttribute("aria-label")), "How it fits");
  assert.notEqual(await page.evaluate(() => getComputedStyle(document.querySelector("mermarch-diagram").shadowRoot.querySelector("text")).fontSize), "40px");
  // Each drawing has fonts of its own, and they load.
  const fonts = await page.evaluate(async () => {
    await Promise.all([...document.fonts].map((f) => f.load()));
    const used = [...document.querySelectorAll("mermarch-diagram")].flatMap((d) => [...d.shadowRoot.querySelectorAll("text")].map((t) => getComputedStyle(t).fontFamily.split(",")[0].replaceAll(/["']/g, "")));
    return { have: [...document.fonts].map((f) => f.family.replaceAll('"', "")), used: [...new Set(used)] };
  });
  assert.ok(fonts.used.length >= 3 && fonts.used.every((f) => fonts.have.includes(f)), JSON.stringify(fonts));
  // The interactive page works in its frame, and can't reach out of it.
  const frame = page.frameLocator("#live iframe");
  await frame.getByText("Alpha").first().waitFor();
  assert.equal(await page.evaluate(() => document.querySelector("#live").shadowRoot.querySelector("iframe").sandbox.contains("allow-same-origin")), false);
  // One further down waits, then draws when it's near.
  assert.equal(await page.evaluate(() => document.querySelector("#far").shadowRoot.childElementCount), 0);
  await page.evaluate(() => document.querySelector("#far").scrollIntoView());
  await inside("#far");
  // It draws again when the source or a setting changes.
  await page.evaluate(() => { document.querySelector("#bad").source = 'a = app "Mended"'; });
  await page.waitForFunction(() => document.querySelector("#bad").shadowRoot.textContent.includes("Mended"));
  const problems = await page.evaluate(() => new Promise((ok) => {
    const d = document.querySelector("#bad");
    d.addEventListener("mermarch-drawn", (e) => ok(e.detail.problems), { once: true });
    d.setAttribute("view", "map");
  }));
  assert.ok(Array.isArray(problems));
  if (shots) {
    await page.evaluate(() => scrollTo(0, 0));
    await page.screenshot({ path: `${shots}/embed.png` });
  }
  assert.deepEqual(bad, []);
  console.log("drawings work in another site's page");
} finally {
  await browser.close();
  host.close();
  site.close();
}
