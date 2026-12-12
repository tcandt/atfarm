const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "..");
const base = "qa/verify-sumon-v2-20261212";
const read = file => JSON.parse(fs.readFileSync(path.join(root, file), "utf8").replace(/^\uFEFF/, ""));
const rows = file => fs.readFileSync(path.join(root, file), "utf8").replace(/^\uFEFF/, "")
  .trim().split(/\r?\n/).filter(Boolean).map(line => JSON.parse(line));
const save = (file, data) => fs.writeFileSync(path.join(root, file), JSON.stringify(data, null, 2) + "\n");
const offline = `${base}/offline-r7`;
const gates = read(`${offline}/offline-gates.json`);
if (Object.values(gates).some(g => g.exit_code !== 0 || !g.build_inputs_unchanged)) {
  throw Error("Latest complete offline gates must pass before publishing the receipt");
}
const benchmark = read("docs/sumon-v2/NAVIGATION_BENCHMARK.json");
benchmark.status = "PARTIAL";
benchmark.improvement_claim = null;
benchmark.comparable_conditions = false;
benchmark.reason = "Different start maps and open dialogs; no matched before/after experiment.";
benchmark.samples = [];
for (const run of ["live-r3-attached", "live-r4", "live-r5", "live-r6", "live-r6-resume"]) {
  const file = `${base}/${run}/observations.jsonl`;
  if (!fs.existsSync(path.join(root, file))) continue;
  const data = rows(file);
  if (!data.length) continue;
  const processes = [...new Set(data.flatMap(r => (r.processes || []).map(p => `${p.ProcessName}:${p.Id}`)))];
  const metrics = processes.map(key => {
    const observations = data.flatMap(r => (r.processes || [])
      .filter(p => `${p.ProcessName}:${p.Id}` === key).map(p => ({...p, at_ms:r.at_ms})));
    const first = observations[0], last = observations.at(-1);
    const seconds = (last.at_ms - first.at_ms) / 1000;
    const cpu = last.CPU - first.CPU;
    return {process:key, samples:observations.length,
      cpu_percent_one_logical_core:seconds > 0 && cpu >= 0 ? +(cpu / seconds * 100).toFixed(2) : null,
      peak_working_set_bytes:Math.max(...observations.map(p => p.WorkingSet64)),
      peak_private_bytes:Math.max(...observations.map(p => p.PrivateMemorySize64))};
  });
  const transitions = data.filter((r, i) => i === 0 || r.map !== data[i-1].map)
    .map(r => ({at_ms:r.at_ms, map:r.map}));
  benchmark.samples.push({run, evidence:file, duration_ms:data.at(-1).at_ms-data[0].at_ms,
    observer_samples:data.length, map_transitions:transitions, processes:metrics,
    move_commands_per_second:null, clicks_per_second:null, runtime_reads_per_second:null,
    processing_latency_ms:null, path_recalculations:null, duplicate_dispatches:null,
    unsupported_metrics_reason:"Observer samples snapshots/process counters, not all native sends or internal reads."});
}
save("docs/sumon-v2/NAVIGATION_BENCHMARK.json", benchmark);
const report = read("docs/sumon-v2/DAILY_QUEST_TEST_REPORT.json");
report.overall = "PARTIAL";
report.live_verified = false;
report.offline_evidence = `${offline}/offline-gates.json`;
report.canonical_binary_sha256 = gates.host_build.canonical_binary_sha256;
report.cargo_lock_sha256 = gates.host_build.cargo_lock_sha256;
for (const item of report.cases) {
  item.actual = "No matching live initial state exercised in this session.";
  item.live_status = "UNVERIFIED";
  item.offline_status = "Latest five offline gates passed; fixture coverage does not certify this live scenario.";
  item.evidence = [];
}
function record(id, status, actual, evidence) {
  Object.assign(report.cases.find(c => c.id === id), {live_status:status, actual, evidence});
}
const r5 = `${base}/live-r5/observations.jsonl`;
record(2, "PARTIAL", "RAM completed counter remained 1; accepted count/server day/reset remain unknown.", [r5]);
record(3, "FAILED", "Mission 1714 remained 11/30; routing reached own school then stopped on incomplete master page. Later source correction has separate evidence.", [r5]);
record(6, "UNVERIFIED", "Mission 1729 mapping is OPERATOR_REPORTED; current character has mission 1714, no independent kill-credit witness.", ["profiles/kht2/data/QUEST_TARGET_MAPPING.json"]);
record(7, "PARTIAL", "Own-school map 312 reached; incomplete master page exposed missing fallback handling.", [r5]);
record(9, "PARTIAL", "Native envoy option moved map 300 to own school 312; later route did not complete the hunt.", [r5]);
record(12, "PARTIAL", "Two ActionPoint attempts reached fallback; full alternative route still requires live completion.", [`${offline}/cargo_test.log`, r5]);
record(15, "PARTIAL", "New ATFarm process resumed existing mission 1714/11 of 30 and completed count 1, without inventing history.", [`${base}/live-r5/session.json`, r5]);
record(18, "PARTIAL", "Unreviewed master page stopped NEEDS_ATTENTION; forensic recorded zero blind selections. Exact-page correction subsequently dismissed the page and moved toward hunting route.", ["diagnostics/unknown/ld-1_1797052251446/incident.json", `${offline}/cargo_test.log`, `${base}/live-r6/observations.jsonl`]);
if (fs.existsSync(path.join(root, `${base}/live-r6-resume/observations.jsonl`))) {
  const data = rows(`${base}/live-r6-resume/observations.jsonl`);
  const start = data[0], end = data.at(-1);
  report.latest_live = {evidence:`${base}/live-r6-resume/observations.jsonl`, start_map:start.map,
    final_map:end.map, final_state:end.state, final_missions:end.missions,
    final_log:end.latest_log, completed_cycle:false};
  record(3, "FAILED", "Latest route left master dialogue and resumed in map 350, then stopped NAV_EXACT_NPC_IDENTITY_MISSING; mission 1714 remained 11/30.", [report.latest_live.evidence]);
  record(13, "PARTIAL", "Map transition stopped MAP_CHANGE_UNSETTLED; a subsequent bounded run synchronized map 350, then stopped on missing NPC identity.", [`${base}/live-r6/observations.jsonl`, report.latest_live.evidence]);
}
save("docs/sumon-v2/DAILY_QUEST_TEST_REPORT.json", report);
save(`${base}/verification-summary.json`, {
  status:"PARTIAL", full_workflow_accepted:false,
  gates:Object.fromEntries(Object.entries(gates).map(([name, g]) => [name, {
    exit_code:g.exit_code, tests_passed:g.tests_passed, raw_log:g.raw_log,
  }])),
  canonical_binary_sha256:gates.host_build.canonical_binary_sha256,
  cargo_lock_sha256:gates.host_build.cargo_lock_sha256,
  build_inputs_unchanged:gates.host_build.build_inputs_unchanged,
  live_report:"docs/sumon-v2/DAILY_QUEST_TEST_REPORT.json",
  benchmark:"docs/sumon-v2/NAVIGATION_BENCHMARK.json",
});
console.log(JSON.stringify({status:"PARTIAL", binary:gates.host_build.canonical_binary_sha256,
  samples:benchmark.samples.length, cases:report.cases.length}));
