// Opens every page of site/out at two widths, and fails on an error, a request
// to another site, or a page that scrolls sideways.
//   node site/test.mjs PLAYWRIGHT [CHROMIUM] [PICTURES]
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { extname, normalize } from "node:path";

const [, , playwright, executablePath, shots] = process.argv;
const { chromium } = createRequire(import.meta.url)(playwright);
const root = new URL("out", import.meta.url).pathname;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".svg": "image/svg+xml", ".ttf": "font/ttf" };
// Under a folder, as GitHub Pages serves it, so a link from the root shows up.
const server = createServer((q, r) => {
  try {
    const path = normalize(decodeURIComponent(new URL(q.url, "http://x").pathname));
    assert.ok(path.startsWith("/mermarch/"));
    const data = readFileSync(root + path.slice("/mermarch".length));
    r.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" }).end(data);
  } catch {
    r.writeHead(404).end();
  }
}).listen(0, "127.0.0.1");
await new Promise((r) => server.once("listening", r));
const site = `http://127.0.0.1:${server.address().port}`;
const pages = ["index.html", "play/index.html", "404.html", "third-party.html", "examples/report.html", ...readdirSync(`${root}/docs`).map((f) => `docs/${f}`)];

const browser = await chromium.launch(executablePath ? { executablePath } : {});
const bad = [];
let now;
async function tab(width, name) {
  const page = await browser.newPage({ viewport: { width, height: 860 } });
  // The page for a wrong address names the real site.
  await page.route("https://thomasteoh.github.io/**", (r) => r.fulfill({ status: 200, body: readFileSync(root + new URL(r.request().url()).pathname.slice("/mermarch".length)), contentType: types[extname(r.request().url())] }));
  page.on("console", (m) => m.type() === "error" && !m.location().url.endsWith("/favicon.ico") && bad.push(`${name()}: ${m.text()}`));
  page.on("pageerror", (e) => bad.push(`${name()}: ${e}`));
  page.on("response", (r) => r.status() >= 400 && !r.url().endsWith("/favicon.ico") && bad.push(`${name()}: ${r.status()} for ${r.url()}`));
  page.on("request", (r) => /^https?:/.test(r.url()) && !r.url().startsWith(site) && !r.url().startsWith("https://thomasteoh.github.io/mermarch/") && bad.push(`${name()}: asked for ${r.url()}`));
  return page;
}

async function look(path, width) {
  const name = `${path} at ${width}`;
  const page = await tab(width, () => name);
  await page.goto(`${site}/mermarch/${path}`);
  await page.evaluate(() => document.querySelectorAll("[loading]").forEach((e) => (e.loading = "eager")));
  await page.waitForLoadState("networkidle");
  await page.waitForFunction(() => [...document.images].every((i) => i.complete), null, { timeout: 20000 }).catch(() => {});
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  if (wide > 0) bad.push(`${name}: scrolls sideways by ${wide}px`);
  const broken = await page.$$eval("img", (all) => all.filter((i) => !i.naturalWidth).map((i) => i.src));
  broken.forEach((src) => bad.push(`${name}: no picture ${src}`));
  if (shots) await page.screenshot({ path: `${shots}/${path.replaceAll("/", "-")}-${width}.png`, fullPage: true });
  await page.close();
}

try {
  const todo = [1360, 390].flatMap((w) => pages.map((p) => [p, w]));
  await Promise.all(Array.from({ length: 5 }, async () => {
    for (let next; (next = todo.pop()); ) await look(...next);
  }));
  for (const width of [1360]) {
    const page = await tab(width, () => now);
    if (width === 1360) {
      // Every page of the docs is in the list, on the first page too.
      now = "the menu";
      await page.goto(`${site}/mermarch/docs/start.html`);
      const count = readdirSync(`${root}/docs`).length;
      assert.equal(await page.locator("#menu li a:visible").count(), count);
      await page.setViewportSize({ width: 390, height: 800 });
      assert.equal(await page.locator("#menu").isVisible(), false);
      await page.click(".menu");
      assert.equal(await page.locator("#menu summary:visible").count(), 9);
      assert.equal(await page.locator("#menu [aria-current]").isVisible(), true);
      if (shots) await page.screenshot({ path: `${shots}/menu.png` });
      await page.locator("#menu summary").getByText("Views", { exact: true }).click();
      await page.click('#menu a[href="map.html"]');
      await page.waitForURL(/docs\/map\.html/);
      await page.click(".menu");
      await page.click(".close button");
      assert.equal(await page.locator("#menu").isVisible(), false);
      // Widening the window brings the list back beside the page.
      await page.setViewportSize({ width: 1360, height: 860 });
      await page.waitForFunction(() => document.querySelectorAll("#menu details:not([open])").length === 0);
      assert.equal(await page.locator("#menu li a:visible").count(), count);
      now = "the embed script";
      await page.goto(`${site}/mermarch/docs/embed.html`);
      await page.waitForFunction(() => document.querySelector("mermarch-diagram")?.shadowRoot.querySelector("svg"));
      await page.locator("mermarch-diagram[interactive]").scrollIntoViewIfNeeded();
      await page.frameLocator("mermarch-diagram[interactive] iframe").getByText("Oven plan").first().waitFor();
      now = "search";
      await page.goto(`${site}/mermarch/docs/start.html`);
      await page.keyboard.press("/");
      await page.keyboard.type("dead letter");
      await page.waitForSelector("#found a");
      await page.keyboard.press("Enter");
      await page.waitForURL(/docs\/events\.html/);
      // The demo draws what's typed, shows a broken rule, and can focus.
      now = "the demo";
      await page.goto(`${site}/mermarch/index.html`);
      await page.waitForSelector("#demo-drawing svg");
      const demo = (sel) => page.locator(`#demo ${sel}`);
      for (const v of ["Layers", "Map", "Matrix", "Transit", "Flow"]) {
        await demo(".views").getByText(v, { exact: true }).click();
        assert.match(await page.textContent("#demo-says"), /^Drawn here/, v);
      }
      await page.locator("#demo-source").fill('a = app "Typed <here>"\na -> b\n');
      await page.waitForFunction(() => document.querySelector("#demo-drawing svg").textContent.includes("Typed <here>"));
      await page.locator('#demo-drawing [data-id="a"]').last().click();
      await demo("#demo-back").click();
      await page.locator("#demo-source").fill('a = ap "A"');
      await page.waitForSelector("#demo-says.bad");
      assert.match(await page.textContent("#demo-says"), /^Line 1: .*did you mean `app`/);
      await demo(".bar").getByText("Loops").click();
      assert.match(await page.textContent("#demo-says"), /^Drawn here/);
      await demo(".bar").getByText("A broken rule").click();
      assert.match(await page.textContent("#demo-says"), /holds personal data in gold/);
      const fixed = (await page.inputValue("#demo-source")).replace("email: string { from shop.orders.email }", "email: string { from shop.orders.email; masks pii }");
      await page.locator("#demo-source").fill(fixed);
      await page.waitForSelector("#demo-says:not(.bad)");
      // An example opens in the playground as it was written.
      now = "the link to the playground";
      await page.goto(`${site}/mermarch/docs/start.html`);
      const said = await page.textContent(".example pre");
      await page.click(".try a");
      await page.waitForSelector("#drawing svg");
      assert.equal((await page.inputValue("#source")).trim(), said.trim());
    }
    await page.close();
  }
} finally {
  await browser.close();
  server.close();
}
console.log(bad.join("\n") || `${pages.length} pages work at two widths`);
process.exitCode = bad.length ? 1 : 0;
