const fs = require("node:fs");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { chromium } = require(process.env.ATFARM_PLAYWRIGHT_MODULE || "playwright");

(async () => {
  const root = path.resolve(__dirname, "..");
  const output = path.join(__dirname, "verify-sumon-v3-20261212", "screenshots");
  fs.mkdirSync(output, { recursive: true });
  const browser = await chromium.launch({ headless: true, channel: "msedge" });
  const checks = [];
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    for (const [width, height] of [[360,800],[390,844],[768,1024],[1440,900],[1600,1000],[1920,1080],[2048,1320]]) {
      await page.setViewportSize({ width, height });
      await page.goto(pathToFileURL(path.join(root, "docs/sumon-v3/SU_MON_V3_FLOWCHART.html")).href);
      for (let index = 0; index < 8; index++) {
        await page.locator("summary").nth(index).click();
      }
      const result = await page.evaluate(() => {
        const summaries = [...document.querySelectorAll("summary")].map((node) => {
          const box = node.getBoundingClientRect();
          const parent = node.parentElement.getBoundingClientRect();
          return box.left >= parent.left && box.right <= parent.right
            && node.scrollWidth <= node.clientWidth + 1;
        });
        return {
          viewport_width: innerWidth,
          document_width: document.documentElement.scrollWidth,
          sections: document.querySelectorAll("section").length,
          open_steps: document.querySelectorAll("details[open]").length,
          text_fits: summaries.every(Boolean),
          title: document.title,
        };
      });
      if (result.document_width > width || result.sections !== 2 || result.open_steps !== 8 || !result.text_fits) {
        throw Error(`Flowchart layout failed: ${JSON.stringify(result)}`);
      }
      checks.push({ ...result, height, vertical_scroll: "intentional document flow" });
      if (width === 390 || width === 1440) {
        await page.screenshot({ path: path.join(output, `flowchart-${width}.png`), fullPage: true });
      }
    }
    if (errors.length) throw Error(errors.join("\n"));
    fs.writeFileSync(path.join(output, "..", "flowchart-browser-check.json"), JSON.stringify({
      status: "PASS", renderer: "manual HTML", archify_acceptance: false, checks,
    }, null, 2));
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
