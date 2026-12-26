// Draws social.png. Build the website first, as it uses one of its figures.
//   node brand/social.mjs PLAYWRIGHT [CHROMIUM]
import { createRequire } from "node:module";
const [, , playwright, executablePath] = process.argv;
const { chromium } = createRequire(import.meta.url)(playwright);
const browser = await chromium.launch(executablePath ? { executablePath } : {});
const page = await browser.newPage({ viewport: { width: 1280, height: 640 } });
await page.goto(new URL("social.html", import.meta.url).href);
await page.waitForLoadState("networkidle");
await page.screenshot({ path: new URL("social.png", import.meta.url).pathname });
await browser.close();
