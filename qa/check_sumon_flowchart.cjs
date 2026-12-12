const fs = require("node:fs");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium} = require(process.env.ATFARM_PLAYWRIGHT_MODULE || "playwright");

(async () => {
  const root = path.resolve(__dirname, "..");
  const output = path.join(__dirname, "verify-sumon-v2-20261212");
  const browser = await chromium.launch({headless:true,channel:"msedge"});
  try {
    const page = await browser.newPage();
    const checks = [];
    for (const [width,height] of [[360,800],[390,844],[768,1024],[1440,900],[1600,1000],[1920,1080],[2048,1320]]) {
      await page.setViewportSize({width,height});
      await page.goto(pathToFileURL(path.join(root,"docs/sumon-v2/SU_MON_FLOWCHART.html")).href);
      const result = await page.evaluate(() => ({
        viewport_width:innerWidth, document_width:document.documentElement.scrollWidth,
        sections:document.querySelectorAll("section").length,
        title:document.title,
      }));
      if (result.document_width > width || result.sections !== 2) throw Error("Diagram overflow or missing sections");
      checks.push({...result,height,vertical_scroll:"intentional document flow"});
      await page.locator("summary").first().click();
      await page.getByRole("button", {name:"Mở các nhánh"}).click();
      if (await page.locator("details:not([open])").count()) throw Error("Expand branches failed");
      if (width === 390) await page.screenshot({path:path.join(output,"flowchart-mobile.png"),fullPage:true});
    }
    await page.screenshot({path:path.join(output,"flowchart.png"),fullPage:true});
    fs.writeFileSync(path.join(output,"flowchart-browser-check.json"),JSON.stringify({
      status:"PASS",renderer:"manual HTML",archify_showcase:false,checks,
    },null,2));
  } finally { await browser.close(); }
})().catch(e=>{console.error(e.message);process.exitCode=1;});
