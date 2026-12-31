// Run with `node crates/wasm/test/follow.mjs MERMARCH PLAYWRIGHT [CHROMIUM]`.
// It follows a column on the interactive page, as a reader would.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";

const [, , bin, playwright, executablePath] = process.argv;
const { chromium } = createRequire(import.meta.url)(playwright);
const dir = mkdtempSync(`${tmpdir()}/follow-`);
writeFileSync(`${dir}/a.mermarch`, `
class pii "Personal data" { }
term net "Net sales" { means "Sales less refunds"; owner "Finance" }
till = dataset "Till" { id: int key; email: string { class pii }; amount: int { note "As rung up <b>" } }
clean = dataset "Clean" { buyer: string { from till.email; how "sha256"; masks pii }; amount: int { from till.amount; means net; values "1", "2" } }
raw = dataset "Copy" { any: string }
till -[data]-> clean
till -[data]-> raw
`);
execFileSync(bin, ["render", `${dir}/a.mermarch`, "-o", `${dir}/a.html`]);

const browser = await chromium.launch({ executablePath });
try {
  const page = await browser.newPage({ viewport: { width: 1360, height: 820 } });
  const bad = [];
  page.on("console", (m) => m.type() === "error" && bad.push(m.text()));
  page.on("pageerror", (e) => bad.push(String(e)));
  await page.goto(`file://${dir}/a.html`);
  const card = (id) => page.locator(`.view .el[data-id="${id}"]`).first();
  const pills = () => page.locator(".cols-on").allTextContents();

  // A line's tooltip says which columns go along it.
  await page.locator('[data-from="till"][data-to="clean"] .hit').first().hover({ force: true });
  await page.waitForFunction(() => document.body.innerText.includes("email → buyer, sha256"));

  // A column opens to show what's known, and lights its path.
  await card("clean").click();
  await page.locator(".fields button", { hasText: "amount" }).first().click();
  const said = await page.locator(".fields").innerText();
  for (const s of ["Net sales", "Sales less refunds", "Finance"]) assert.ok(said.includes(s), `${s} in ${said}`);
  assert.ok((await pills()).some((t) => t.includes("amount")), String(await pills()));
  // A label below the last card isn't cut off at the edge of the drawing.
  assert.equal(await page.locator(".view > svg").evaluate((e) => getComputedStyle(e).overflow), "visible");
  const address = page.url();
  assert.match(address, /column=amount/);

  // The address opens the same thing, and a note is only ever text.
  const again = await browser.newPage();
  await again.goto(address);
  await again.waitForSelector(".cols-on");
  assert.match(await again.locator(".fields").innerText(), /Net sales/);
  await again.goto("about:blank");
  await again.goto(`file://${dir}/a.html#view=flow&pick=till&column=amount&way=down`);
  await again.waitForSelector(".cols-on");
  assert.match(await again.locator(".fields").innerText(), /As rung up <b>/);
  assert.ok((await again.locator(".cols-on").allTextContents()).some((t) => /perhaps|any/i.test(t)), "the copy could hold it");

  // A column that isn't there does no harm.
  await again.goto("about:blank");
  await again.goto(`file://${dir}/a.html#view=flow&pick=till&column=nope`);
  await again.waitForSelector(".fields");
  assert.equal(await again.locator(".cols-on").count(), 0);

  await page.keyboard.press("Escape");
  assert.equal((await pills()).length, 0);
  assert.deepEqual(bad, []);
  console.log("a column can be followed on the page");
} finally {
  await browser.close();
  rmSync(dir, { recursive: true });
}
