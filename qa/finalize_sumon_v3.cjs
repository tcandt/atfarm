const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const crypto = require("node:crypto");

const root = path.resolve(__dirname, "..");
const evidence = "qa/verify-sumon-v3-20261212";
const docs = path.join(root, "docs/sumon-v3");
const load = (name) => JSON.parse(fs.readFileSync(path.join(root, name), "utf8").replace(/^\uFEFF/, ""));
const write = (name, value) => fs.writeFileSync(path.join(docs, name), JSON.stringify(value, null, 2) + "\n");
const gates = load(`${evidence}/offline-r3/offline-gates.json`);
const session = load(`${evidence}/live-r3/session.json`);
const stopped = load(`${evidence}/live-r3/stopped.json`);
const observations = fs.readFileSync(path.join(root, evidence, "live-r3/observations.jsonl"), "utf8")
  .replace(/^\uFEFF/, "").trim().split(/\r?\n/).map(JSON.parse);
const probe = load(`${evidence}/read-only-probe-r2.json`);
const ui = load(`${evidence}/screenshots/ui-check.json`);
const browser = load(`${evidence}/flowchart-browser-check.json`);
const hash = (name) => crypto.createHash("sha256").update(fs.readFileSync(path.join(root, name))).digest("hex");
if (!Object.values(gates).every((gate) => gate.exit_code === 0 && gate.build_inputs_unchanged)) {
  throw Error("Offline gates have not passed for stable build inputs");
}
if (session.canonical_binary_sha256 !== hash("target/debug/atfarm.exe")) throw Error("Live binary differs");
if (stopped.enabled !== false) throw Error("Device not disarmed");
const samples = observations.filter((row) => row.map != null);
if (!samples.length) throw Error("No actual live snapshots");
const last = samples.at(-1);
const quest = (row) => row.missions.find((mission) => mission.mission_id === 1714);
const blocked = samples.every((row) => row.sumon?.warnings?.some((warning) =>
  warning.code === "QUEST_STATE_UNKNOWN" && warning.blocking));
const unchanged = samples.every((row) => quest(row)?.progress_current === 11 && quest(row)?.progress_target === 30);
const noWalk = samples.every((row) => row.execution_audit?.walk_actions_dispatched === 0);
const tests = gates.cargo_test.raw_output;
const cases = [];
const unitCase = (id, initial, action, expected, names, observed = "Not exercised live") => {
  const passed = names.every((name) => tests.split("\n").some((line) =>
    line.startsWith("test ") && line.includes(name) && line.endsWith(" ... ok")));
  cases.push({ id, initial, action, expected, offline_status: passed ? "VERIFIED" : "UNVERIFIED",
    offline_test_names: names, live_status: "UNVERIFIED", actual_live: observed,
    evidence: [`${evidence}/offline-r3/cargo_test.log`] });
};
const routeTest = ["route_budget_reserves_all_paid_legs_and_never_substitutes_premium_gold"];
for (const silver of [0, 1, 2, 3]) {
  unitCase(`cash-${silver}-silver`, `Level 19; ${silver * 100} cash; two paid legs and a portal alternative`,
    "Plan the complete route", "Use the portal alternative when total fare is unaffordable", routeTest);
}
unitCase("multi-leg", "300 or 599 cash; two paid legs cost 600", "Plan route",
  "Do not start a paid route affordable for only one leg; allow paid route at 600", routeTest);
unitCase("premium-only", "Premium gold present; cash unknown", "Plan paid route",
  "Premium gold does not authorize cash payment", routeTest);
for (const count of [0, 5, 9, 10, 11]) {
  unitCase(`item-${count}`, `${count} required items; supplier unverified`, "Evaluate acquisition",
    count >= 10 ? "No purchase or supplier travel" : "Block before travel until source is verified",
    ["unknown_supplier_never_travels_and_timeout_never_buys_again"]);
}
unitCase("unlock-unknown", "Level or kill credit known; unlock binding absent", "Evaluate prerequisites",
  "QUEST_STATE_UNKNOWN; no inferred main-quest failure", ["unknown_unlock_is_not_inferred_from_kill_credit_or_level"]);
unitCase("insufficient-purchase-cash", "Verified fixture source; insufficient cash", "Request deficit purchase",
  "INSUFFICIENT_SILVER; no pending purchase", ["purchase_is_bounded_and_ack_needs_fresh_item_and_cash"]);
unitCase("full-bag", "Verified fixture source; zero free slots", "Request purchase",
  "INVENTORY_FULL; no buy", ["purchase_is_bounded_and_ack_needs_fresh_item_and_cash"]);
unitCase("price-changed", "Current shop price differs from verified catalog", "Request purchase",
  "Reject mismatching row before buy", ["purchase_is_bounded_and_ack_needs_fresh_item_and_cash"]);
unitCase("purchase-ack", "One pending buy", "Observe unchanged then updated bag/cash",
  "Wait for newer bag and exact debit; no repeat after timeout",
  ["purchase_is_bounded_and_ack_needs_fresh_item_and_cash", "unknown_supplier_never_travels_and_timeout_never_buys_again"]);
unitCase("duplicate-movement", "Same waypoint; ongoing real MPS progress for >1500 ms", "Tick navigation",
  "Keep original dispatch; no-progress later escalates",
  ["moving_destination_keeps_one_dispatch_beyond_old_lease_then_stalls_boundedly"]);
unitCase("terrain-changed", "Previously cached waypoint; new blocked terrain", "Revalidate segment",
  "Cache cannot bypass new obstruction", ["cached_waypoint_and_dispatch_lease_preserve_fresh_segment_guards"]);
for (const [id, initial, expected] of [
  ["main-incomplete", "Confirmed incomplete main quest", "Pause only the dependent workflow; retain quest"],
  ["main-done-item-missing", "Unlock confirmed; item missing", "Acquire only from a verified permitted source"],
  ["main-and-item-missing", "Both conditions missing", "Resolve main/map gate before supplier travel"],
  ["disconnect-moving", "Network disconnect during a real route", "Cancel active movement; resync session before continuing"],
  ["daily-ten", "Actual server daily completed=10", "Stop Sumon; do not accept number 11"],
]) {
  cases.push({ id, initial, action:"Run the production workflow", expected,
    offline_status:"UNVERIFIED", live_status:"UNVERIFIED", actual_live:"Required live initial state unavailable",
    evidence:[] });
}
cases.push({ id:"live-prerequisite-block", initial:"Live map 350; 248 cash; 11 items; mission 1714 at 11/30",
  action:"Enable only Sumon on the canonical r3 binary, stop at NEEDS_ATTENTION, then uncheck",
  expected:"Unknown unlock binding blocks before travel; retain mission and item count",
  offline_status:"VERIFIED", live_status:blocked && unchanged && noWalk ? "VERIFIED" : "FAILED",
  actual_live:{warning:last.sumon?.error_code,mission:quest(last),cash:last.cash,
    walk_actions_dispatched:last.execution_audit?.walk_actions_dispatched,disarmed:!stopped.enabled},
  evidence:[`${evidence}/live-r3/session.json`,`${evidence}/live-r3/observations.jsonl`,`${evidence}/live-r3/stopped.json`] });
write("SU_MON_V3_TEST_REPORT.json", {
  schema_version:1,date:"2026-12-12",status:"PARTIAL",full_workflow_acceptance:"NOT ACCEPTED",
  fixture_policy:"Offline fixtures establish code behavior only; they are not live gameplay witnesses.",
  canonical_binary_sha256:session.canonical_binary_sha256,cargo_lock_sha256:hash("Cargo.lock"),
  gates:Object.fromEntries(Object.entries(gates).map(([name, gate]) => [name, {
    command:gate.command,exit_code:gate.exit_code,tests_passed:gate.tests_passed ?? null,
    build_inputs_unchanged:gate.build_inputs_unchanged,evidence:gate.raw_log,
  }])),
  read_only_observation:{mode:probe.mode,game_actions:probe.game_actions,
    sample_count:probe.samples.length,item_counts:probe.samples.map((sample)=>sample.required_item_count),
    latency_ms:probe.samples.map((sample)=>sample.latency_ms),evidence:`${evidence}/read-only-probe-r2.json`},
  ui_checks:ui.checks,browser_status:browser.status,cases,
});
write("NAVIGATION_COMMAND_TRACE.json", {
  schema_version:1,kind:"bounded_live_prerequisite_stop",session,
  complete_navigation_trace:false,
  limitation:"This session did not navigate; it verifies the pre-travel block only. Native audit is sampled, not a complete event journal.",
  observations:samples.map((row)=>({
    at_ms:row.at_ms,map:row.map,position:row.position,phase:row.sumon?.phase,
    warning:row.sumon?.error_code,navigation:row.navigation,audit:row.execution_audit,
  })),
  final_device_enabled:stopped.enabled,evidence:`${evidence}/live-r3/observations.jsonl`,
});
const resourceRows = new Map();
for (const row of observations) {
  for (const process of row.processes ?? []) {
    const key = `${process.ProcessName}:${process.Id}`;
    if (!resourceRows.has(key)) resourceRows.set(key, []);
    resourceRows.get(key).push({at_ms:row.at_ms,...process});
  }
}
const cores = os.cpus().length;
const resources = [...resourceRows.values()].map((rows)=>{
  const cpu = rows.slice(1).map((row,index)=>{
    const previous=rows[index];
    return (row.CPU-previous.CPU) / ((row.at_ms-previous.at_ms)/1000) / cores * 100;
  }).filter(Number.isFinite);
  const memory=rows.map((row)=>row.WorkingSet64);
  const average=(values)=>values.length?values.reduce((sum,value)=>sum+value,0)/values.length:null;
  return {process:rows[0].ProcessName,samples:rows.length,
    working_set_bytes_average:average(memory),working_set_bytes_peak:Math.max(...memory),
    cpu_machine_capacity_percent_average:average(cpu),cpu_machine_capacity_percent_peak:cpu.length?Math.max(...cpu):null};
});
write("NAVIGATION_BENCHMARK_BEFORE_AFTER.json", {
  schema_version:1,status:"UNVERIFIED",matched_route_comparison:false,
  before:null,after:null,improvement_claim:null,
  reason:"No same-route before/after traversal was completed; current live run stopped at the prerequisite gate.",
  requested_routes:["city to own-school envoy","envoy to school","Tuong Duong to another city",
    "city to Giang Tan","another school to own school"].map((route)=>({route,status:"UNVERIFIED",before:null,after:null})),
  ancillary_observation:{kind:"blocked_workflow_process_samples",elapsed_ms:observations.at(-1).at_ms-observations[0].at_ms,
    logical_processors:cores,cpu_formula:"delta process CPU seconds / elapsed seconds / logical processors * 100",
    resources,game_clicks:null,recoveries:null,navigation_success_rate:null,
    note:"Short startup/blocked samples are not navigation performance or CPU/RAM improvement evidence."},
  evidence:[`${evidence}/live-r3/observations.jsonl`],
});
console.log(JSON.stringify({gates:"PASS",rust_tests:gates.cargo_test.tests_passed,
  desktop_tests:gates.desktop_test.tests_passed,live_pretravel_block:blocked&&unchanged&&noWalk,
  canonical_binary_sha256:session.canonical_binary_sha256,full_workflow:"NOT ACCEPTED"}));
