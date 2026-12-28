// Run with `node crates/wasm/test/portable.mjs FILE PLAYWRIGHT [CHROMIUM] [PICTURES]`.
// It opens the portable page from the disk with no network, and saves from it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const [, , file, playwright, executablePath, shots] = process.argv;
const { chromium } = createRequire(import.meta.url)(playwright);
const browser = await chromium.launch(executablePath ? { executablePath } : {});
try {
  const context = await browser.newContext({ offline: true, viewport: { width: 1360, height: 820 }, acceptDownloads: true });
  const page = await context.newPage();
  const [bad, asked] = [[], []];
  page.on("console", (m) => m.type() === "error" && bad.push(m.text()));
  page.on("pageerror", (e) => bad.push(String(e)));
  page.on("request", (r) => /^https?:/.test(r.url()) && asked.push(r.url()));
  await page.goto(`file://${resolve(file)}`);
  await page.waitForSelector("#drawing svg");
  assert.equal(await page.textContent("#state"), "No problems");
  if (shots) await page.screenshot({ path: `${shots}/portable.png` });
  const picked = page.waitForEvent("filechooser");
  await page.click("#open");
  await (await picked).setFiles({ name: "kiosk.mermarch", mimeType: "text/plain", buffer: Buffer.from('kiosk = app "Kiosk"\nkiosk -> till\n') });
  await page.waitForSelector('#drawing [data-id="kiosk"]');
  const starts = { mermarch: "kiosk = app", svg: "<svg", png: "\x89PNG", html: "<!doctype html>" };
  for (const [ending, want] of Object.entries(starts)) {
    const saved = page.waitForEvent("download");
    await page.selectOption("#save", ending);
    const got = await saved;
    assert.equal(got.suggestedFilename(), `kiosk.${ending}`);
    const data = readFileSync(await got.path(), "latin1");
    assert.ok(data.toLowerCase().startsWith(want.toLowerCase()), `${ending} starts ${data.slice(0, 20)}`);
  }
  assert.deepEqual([bad, asked], [[], []]);
  console.log("the portable page works offline");
} finally {
  await browser.close();
}
