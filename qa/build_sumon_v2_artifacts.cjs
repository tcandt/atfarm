const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const root = path.resolve(__dirname, "..");
const out = path.join(root, "docs/sumon-v2");
const read = p => JSON.parse(fs.readFileSync(path.join(root,p), "utf8").replace(/^\uFEFF/, ""));
const digest = p => crypto.createHash("sha256").update(fs.readFileSync(path.join(root,p))).digest("hex");
const write = (name, value) => fs.writeFileSync(path.join(out, name), JSON.stringify(value, null, 2)+"\n");
fs.mkdirSync(out,{recursive:true});
const sources = Object.fromEntries([
  "profiles/kht2/kb/maps_catalog.json", "profiles/kht2/kb/xaphu_routes.json",
  "profiles/kht2/kb/minimap_npcs.json", "profiles/kht2/kb/dialogs_catalog.json",
  "profiles/kht2/data/route-dialogs.json", "profiles/kht2/data/sumon-dialogs.json",
  "profiles/kht2/data/QUEST_TARGET_MAPPING.json"
].map(p => [p,digest(p)]));
const metadata = {schema_version:1, generated_by:"qa/build_sumon_v2_artifacts.cjs",
  status:"PARTIAL", sources, live_verified:false};
const schools = [
  [1,204,"Thiếu Lâm"],[2,312,"Võ Đang"],[3,303,"Nga Mi"],[4,209,"Cái Bang"],
  [5,305,"Đường Môn"],[6,219,"Dương Môn"],[7,407,"Ngũ Độc"],[8,509,"Côn Lôn"],
  [9,404,"Thúy Yên"],[10,152,"Minh Giáo"]
];
const schoolIds = new Set(schools.map(s=>s[1]));
const npcSource = read("profiles/kht2/kb/minimap_npcs.json").npcs;
const routes = read("profiles/kht2/kb/xaphu_routes.json").routes;
const reviewed = read("profiles/kht2/data/route-dialogs.json").rules;
const rawDialogs = read("profiles/kht2/kb/dialogs_catalog.json").live_harvested;
write("QUEST_TARGET_MAPPING.json", read("profiles/kht2/data/QUEST_TARGET_MAPPING.json"));
write("SCHOOL_CATALOG.json", {...metadata, schools:schools.map(([sect_id,map_id,name])=>({
  sect_id,map_id,name,master_npc:sect_id===2?"Tử Hạc chân nhân":null,
  master_status:sect_id===2?"PRIOR_LIVE_OBSERVATION":"UNVERIFIED",
  return_route_candidates:routes.filter(r=>r.target_map_id===map_id).length,
  full_cycle_status:"UNVERIFIED"
}))});
write("NPC_CATALOG.json", {...metadata, npcs:npcSource
  .filter(n=>schoolIds.has(n.map_id)||["Sứ giả môn phái","Tiếp dẫn môn phái"].includes(n.npc_name))
  .map(n=>({...n, runtime_id:null, status:"STATIC_CATALOG", conditions:null,
    reviewed_exit:reviewed.find(r=>r.source_map_id===n.map_id&&r.npc_name===n.npc_name)??null}))});
write("NPC_DIALOG_CATALOG.json", {...metadata, reviewed_routes:reviewed,
  reviewed_master_rules:read("profiles/kht2/data/sumon-dialogs.json"),
  observations:rawDialogs.filter(d=>schoolIds.has(d.map_id)||/sứ giả môn phái/i.test(d.text??""))
    .map(d=>({key:d.key,map_id:d.map_id,npc_name:d.npc_name,text:d.text,options:d.options,
      destination_map:null,status:"OBSERVED_PAGE_ONLY",runtime_enabled:false})),
  unknowns:[{npc:"Hồng Thất",map_id:209,status:"UNVERIFIED_ROUTE",
    operator_label:"Có việc gấp! Xin đưa ta xuống núi !"},
    {npc:"Hùng Lập",map_id:407,status:"UNVERIFIED_DIALOG"}]});
const maps=read("profiles/kht2/kb/maps_catalog.json").maps;
write("MAP_CATALOG.json", {...metadata,maps:maps.map(m=>({...m,
  classification:schoolIds.has(m.map_id)?"SCHOOL":m.map_type==="safe_town"?"CITY":
    m.map_type==="combat"?"HUNTING":"UNKNOWN", status:"STATIC_CATALOG"}))});
const edges=routes.map((r,index)=>({...r,id:`route-${index}`,
  observed_duration_ms:null,item_cost:null,success_rate:null,
  availability:"RECHECK_AT_DISPATCH",status:"STATIC_CATALOG"}));
write("MAP_GRAPH.json",{...metadata,algorithm:"existing WorldCatalogs Dijkstra",edges});
write("RETURN_ROUTE_CATALOG.json",{...metadata,
  same_school:"Direct exact master approach through existing navigator",
  routes:edges.filter(r=>schoolIds.has(r.source_map_id)||schoolIds.has(r.target_map_id)),
  unverified_methods:["return-school skill","return-school charm","unmeasured item costs"]});
const scenarios=[
  ["0/10","Sync RAM before accepting","No acceptance while accepted/day unknown"],
  ["Partly completed today","Resync server counters","No local-only counter"],
  ["Active quest","Resume hunting","Preserve actual target and progress"],
  ["Active tenth","Continue then submit","Do not reject active tenth"],
  ["Completed 10/10","Probe workflow","Done only for Sumon"],
  ["Phi tặc #1729","Select entity","Exact Trộm vặt; independent credit witness required"],
  ["Own school","Plan return","Direct master, no city detour"],
  ["Other school","Plan return","Reviewed exit then envoy"],
  ["City","Plan return","Envoy bound to own school"],
  ["Hunting field","Plan return","Verified available route"],
  ["No teleport item","Plan route","Use available verified method"],
  ["Main route unavailable","Fallback","Bounded exclusion and alternative"],
  ["Stuck movement","Observe progress","Bounded recovery or unknown"],
  ["Disconnected","Read state","No dispatch"],
  ["Restarted tool","Rehydrate","No invented completion history"],
  ["Reward unconfirmed","Wait for RAM ACK","No repeated submission; bounded timeout"],
  ["Server reset","Resync day/counters","No host-date reset assumption"],
  ["Changed NPC dialogue","Bind whitelist","Zero unknown option clicks"],
  ["Quest unreadable","Read state","Unknown, no new acceptance"],
  ["Concurrent move intents","Arbitrate","One scheduler/dispatch owner"]
];
write("DAILY_QUEST_TEST_REPORT.json",{...metadata,overall:"UNVERIFIED",
  cases:scenarios.map(([initial_state,action,expected],i)=>({
    id:i+1,initial_state,action,expected,actual:null,live_status:"UNVERIFIED",
    evidence:[],offline_status:"See offline-gates.json; fixtures do not establish live PASS"
  }))});
if (!fs.existsSync(path.join(out,"NAVIGATION_BENCHMARK.json"))) {
  write("NAVIGATION_BENCHMARK.json",{...metadata,status:"UNVERIFIED",
    before:null,after:null,comparable_conditions:false,
    improvement_claim:null,reason:"No matched live before/after route samples yet."});
}
console.log(JSON.stringify({output:out,maps:maps.length,routes:routes.length,
  school_npcs:npcSource.filter(n=>schoolIds.has(n.map_id)).length}));
