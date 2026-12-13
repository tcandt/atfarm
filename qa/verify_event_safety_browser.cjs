// Local QA only. This browser never controls gameplay.
const { chromium } = require("playwright");
const fs = require("node:fs/promises");
const path = require("node:path");

async function main() {
  const output = path.resolve(process.env.ATFARM_QA_OUT || "qa/verify-event-awareness-20261213");
  await fs.mkdir(path.join(output, "screenshots"), { recursive: true });
  const browser = await chromium.launch({ headless: true });
  const checks = [];
  const errors = [];
  const observation = JSON.parse(await fs.readFile(
    "docs/research/main-quest-lv1-76/CURRENT_QUEST_SAFETY.json", "utf8"));
  const checkpoint = JSON.parse(await fs.readFile(
    "docs/research/main-quest-lv1-76/CURRENT_QUEST_EXECUTION.json", "utf8"));
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
  page.on("pageerror", (error) => errors.push(error.message));
  const url = "http://127.0.0.1:8784/QUEST_ROADMAP_LV1_76.html";
  async function check(name, actual, expected) {
    const passed = actual === expected;
    checks.push({ name, passed, actual, expected });
    if (!passed) throw new Error(`${name}: ${actual} != ${expected}`);
  }
  try {
    await page.goto(url);
    await check("six_existing_tabs", await page.getByRole("tab").count(), 6);
    const embedded = await page.locator("#research-data").textContent();
    const saved = JSON.parse(embedded).execution;
    await check("checkpoint_map_sync", saved.map_id, checkpoint.map_id);
    await check("checkpoint_state_sync", saved.execution.state, checkpoint.execution.state);
    await check("checkpoint_version_sync", saved.execution.workflow_version, checkpoint.execution.workflow_version);
    const safety = await page.locator("#safety-observation").innerText();
    const live = observation.mode === "LIVE_RUNTIME_SAFETY_OBSERVATION";
    await check("observation_provenance", safety.includes(live ? "ATFarm live:" : "0 hành động game"), true);
    if (live) {
      await check("live_walk_audit", safety.includes(`${observation.execution_audit.walk_actions_dispatched} lệnh đi`), true);
      await check("safe_map_ack", safety.includes(`ACK bản đồ an toàn: ${observation.safe_map_ack}`), true);
      await check("pending_recovery_preserved", safety.includes(observation.quest_safety.state), true);
    }
    await check("unknown_not_zero", safety.includes("RAM: UNKNOWN / 10"), true);
    await check("operator_count_separate", safety.includes("1 / 10") && safety.includes("USER_REPORTED_UI"), true);
    await page.screenshot({ path: path.join(output, "screenshots/roadmap-safety-desktop.png") });
    for (const tab of ["graph", "list", "detail", "maps", "evidence", "overview"]) {
      await page.locator(`[data-tab="${tab}"]`).click();
      await check(`tab_${tab}`, await page.locator(`#${tab}`).isVisible(), true);
    }
    await page.locator('[data-tab="graph"]').click();
    await page.waitForFunction(() => typeof cy !== "undefined" && cy.nodes().length > 0);
    await check("graph_nodes_rendered", await page.evaluate(() => cy.nodes().length > 0), true);
    await check("graph_canvas_visible", await page.locator("#quest-graph canvas").first().isVisible(), true);
    await page.screenshot({ path: path.join(output, "screenshots/roadmap-safety-graph.png") });
    await page.locator('[data-tab="overview"]').click();
    await page.setViewportSize({ width: 390, height: 844 });
    await check("mobile_safety_width", await page.locator("#safety-observation").evaluate(
      (el) => el.scrollWidth <= el.clientWidth + 1), true);
    await page.screenshot({ path: path.join(output, "screenshots/roadmap-safety-mobile.png") });
    await check("page_errors", errors.length, 0);
  } finally {
    await fs.writeFile(path.join(output, "browser-validation.json"), JSON.stringify({
      scope: "OFFLINE_HTML_BROWSER_QA", url, checks, errors, gameplay_actions: 0,
    }, null, 2));
    await browser.close();
  }
  console.log(`${checks.length} browser assertions passed; gameplay_actions=0`);
}
main().catch((error) => { console.error(error.message); process.exitCode = 1; });
