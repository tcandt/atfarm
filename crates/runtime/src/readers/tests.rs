use super::*;
use atfarm_contracts::RepairItemFacts;

fn put(bytes: &mut [u8], offset: usize, value: i32) {
    bytes[offset..offset+4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn u143_task_source_and_killer_condition_vptr_parsing() {
    let base = 0xA0000000;
    let mut tracker = vec![0; tasks::TRACKER_COUNT * tasks::TRACKER_STRIDE];
    for (i, id) in [1607, 756, 741].into_iter().enumerate() {
        let record = &mut tracker[i*tasks::TRACKER_STRIDE..(i+1)*tasks::TRACKER_STRIDE];
        put(record, 0, id);
        put(record, 0x1604, 1);
        put(record, 0x164, 1); // completed grain is not kill count.
    }
    let parsed = tasks::parse_tracker(&tracker).unwrap();
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[&1607].primary_grains[0].completed, 1);
    assert!(parsed[&1607].step_id.is_none());
    let mut source = vec![0; 0x24C];
    put(&mut source, 0, 1);
    put(&mut source, 4, 0x400000);
    put(&mut source, 0x58, 1607);
    assert_eq!(tasks::SOURCE_OFFSET, 0x97B4);
    assert_eq!(tasks::source_condition_pointers(&source), Some(vec![(1607, 0x400000)]));
    let mut condition = vec![0; 0x128];
    put(&mut condition, 0, (base + tasks::KILLER_VPTR_RVA) as i32);
    put(&mut condition, 4, 1607);
    put(&mut condition, 8, 0);
    put(&mut condition, 0x11C, 71);
    put(&mut condition, 0x120, 30);
    put(&mut condition, 0x124, 23);
    let killer = tasks::parse_killer(&condition, base, 1607).unwrap();
    assert_eq!((killer.current, killer.required, killer.completed), (23, 30, false));
    put(&mut condition, 0x120, -2);
    put(&mut condition, 0x124, -1);
    assert!(tasks::parse_killer(&condition, base, 1607).unwrap().completed); // signed setge
    assert!(tasks::parse_killer(&condition, base+4, 1607).is_none());
    assert!(tasks::parse_killer(&condition, base, 741).is_none());
    assert!(tasks::ktask_address(0x400000, 4999).is_some());
    assert!(tasks::ktask_address(0x400000, 5000).is_none());
    assert_eq!(roots::TRACKER_RVA, 0x01B10BBC);
    put(&mut source, 0, 11);
    assert!(tasks::source_condition_pointers(&source).is_none());
    assert!(!valid_range(0xffff0000, 4));
    assert!(!valid_range(4, 4));
}

#[test]
fn u144_npc_kind_filter_uses_d4_not_legacy_71_and_excludes_kind10_ambient() {
    assert_eq!(npcs::classify(10), npcs::NpcDomain::Other);
    assert_eq!(npcs::classify(-1), npcs::NpcDomain::Other);
    assert_eq!(npcs::classify(0), npcs::NpcDomain::Combat);
    assert_eq!(npcs::classify(5), npcs::NpcDomain::Player);
    assert_eq!(npcs::classify(3), npcs::NpcDomain::Other);
    assert_eq!(npcs::classify(6), npcs::NpcDomain::Dialog);
    let mut header = vec![0; 0xD8];
    put(&mut header, 4, 756);
    put(&mut header, 0x0C, 100);
    header[0x71] = 3;
    put(&mut header,0xD4,6);
    let name = "Sứ giả môn phái".as_bytes();
    header[0x44..0x44+name.len()].copy_from_slice(name);
    let mut xy = vec![0; 8];
    put(&mut xy, 0, 183*256);
    put(&mut xy, 4, 185*512);
    let mut template_state = vec![0; 0x158];
    put(&mut template_state, 0, 0x11223344);
    let npc = npcs::parse_dialog(9, &header, &xy, &template_state).unwrap();
    assert_eq!(npc.template_key, 0x11223344);
    assert_eq!((npc.pos_x, npc.pos_y, npc.raw_kind), (183, 185, 3));
    assert_eq!(npc.runtime_kind,Some(6));
    header[0x71] = 10;
    put(&mut header,0xD4,10);
    assert!(npcs::parse_dialog(9, &header, &xy, &template_state).is_none());
}

#[test]
fn u147_skill_list_base_level_and_team_trade_read_only_snapshots() {
    assert_eq!(skills::SKILL_LIST_OFFSET, 0x6FFC);
    let mut slots = vec![0; 63*12];
    put(&mut slots, 0, 147);
    slots[4] = 1;
    slots[5] = 255; // byte after level must not become u16 level 65281
    put(&mut slots, 62*12, 148);
    slots[62*12+4] = 9;
    let skills = skills::parse(&slots).unwrap();
    assert_eq!(skills.len(), 2);
    assert_eq!((skills[0].level, skills[1].level), (1, 9));
    assert!(super::skills::parse(&slots[..slots.len()-1]).is_none());
    let mut team_bytes = vec![0; 0xF4];
    put(&mut team_bytes, 0x0C, 1);
    team_bytes[0xF0] = 8;
    team_bytes[0xF1] = 0xff; // count is u8, not a dword
    for i in 0..8 { put(&mut team_bytes, 0xB8+i*4, i as i32+1); }
    let team = team::parse(5, &team_bytes).unwrap();
    assert_eq!(team.members.len(), 8);
    assert_eq!(team.captain_dw_id, Some(team.members[0].dw_id));
    assert!(team.members.iter().all(|member| member.position.is_none()));
    team_bytes[0xF0] = 9;
    assert!(team::parse(5, &team_bytes).is_none());
    let mut offers = vec![0; 2*0x1C];
    put(&mut offers, 4, 25);
    put(&mut offers, 0x1C+4, 26);
    let offers = trade::parse_offers(&offers).unwrap();
    assert_eq!((offers[0].object, offers[1].object), (25, 26));
    assert!(!atfarm_contracts::TradeSnapshot::default().bilateral_ack_verified);
    let mut attr = vec![0; 0x48];
    put(&mut attr, 0x10, 100);
    put(&mut attr, 0x20, 30);
    let mut gdp = vec![0; 16]; gdp[9] = 108;
    assert_eq!(inventory::parse_repair(&attr, &100i32.to_le_bytes(), &gdp, &[0; 4]),
        Some(RepairItemFacts { max_dur: 100, cur_dur: 30, base_price: 100,
            factor: 0, genre: 0, detail: 108, children_absent_verified: true }));
    assert_eq!(terrain::scene_slot(0x400000, 0, 0), Some(0x432484));
    assert_eq!(terrain::scene_slot(0x400000, -3, -3), Some(0x432424));
}

#[derive(Default)]
struct Memory {
    bytes: std::sync::Mutex<std::collections::BTreeMap<u64, u8>>,
    reads: std::sync::atomic::AtomicUsize,
    failures_remaining: std::sync::atomic::AtomicUsize,
    missing_once_address: std::sync::atomic::AtomicU64,
    mutate_after_batch: std::sync::Mutex<Option<(u64, u64, u32)>>,
}

impl Memory {
    fn write(&self, address: u64, bytes: &[u8]) {
        let mut memory = self.bytes.lock().unwrap();
        for (offset, byte) in bytes.iter().enumerate() { memory.insert(address+offset as u64, *byte); }
    }
    fn word(&self, address: u64, value: u32) { self.write(address, &value.to_le_bytes()); }
}

#[tokio::test]
async fn history_read_rejects_pointer_shifts_and_in_place_text_changes() {
    let base = 0xA0000000;
    let memory = Memory::default();
    memory.word(base + 0x1b1d5b4, 0x400000);
    memory.write(0x400658, &[0; 0x84]);
    memory.word(0x400658, (base + 0x147c5a0) as u32);
    memory.word(0x4006d0, 0x500000);
    memory.word(0x4006d4, 1);
    memory.word(0x4006d8, 120);
    memory.word(0x500000, 0x600000);
    memory.write(0x600000, &[0; 0x58]);
    let message = b"Ti\xd5n \xae\xe9 nhi\xd6m v\xf4: \xa7\xb7 di\xd6t C\xabn \xae\xe5 3/10";
    memory.word(0x600054, message.len() as u32);
    memory.write(0x600264, message);
    memory.write(0x600264 + message.len() as u64, &[0]);
    let reader = RamReader::new(&memory, "fixture", 1, base);
    let observations = quest_history::read(&reader, "fixture-session", 100).await.unwrap();
    assert_eq!(observations.len(), 1);
    let o = &observations[0];
    assert_eq!((o.reported_current, o.reported_required), (3, 10));
    assert!(o.quest_id.is_none() && o.quest_epoch.is_none() && o.received_at_ms.is_none());
    *memory.mutate_after_batch.lock().unwrap() = Some((0x600264, 0x500000, 0x610000));
    assert_eq!(quest_history::read(&reader, "fixture-session", 101).await.unwrap_err(), "HISTORY_IDENTITY_CHANGED");
    memory.word(0x500000, 0x600000);
    *memory.mutate_after_batch.lock().unwrap() = Some((0x600264, 0x600264, 0x12345678));
    assert_eq!(quest_history::read(&reader, "fixture-session", 102).await.unwrap_err(), "HISTORY_ENTRY_CHANGED");
    for text in ["Tiến độ nhiệm vụ: Đã diệt Côn đồ /10",
        "Tiến độ nhiệm vụ: Đã diệt Côn đồ 1/0",
        "Tiến độ nhiệm vụ: Đã diệt Côn đồ 11/10"] {
        assert!(quest_history::parse_kill_message(text).is_none());
    }
}

#[async_trait::async_trait]
impl atfarm_device_adb::ProcessMemoryClient for Memory {
    async fn pidof(&self, _: &str, _: &str) -> Result<Option<u32>, String> { Ok(Some(1)) }
    async fn start_activity(&self, _: &str, _: &str, _: &str) -> Result<(), String> { Ok(()) }
    async fn read_proc_maps(&self, _: &str, _: u32) -> Result<String, String> { Ok(String::new()) }
    async fn sha256_file_cached(&self, _: &str, _: &str, _: &str) -> Result<String, String> { Ok(roots::PINNED_SHA256.into()) }
    async fn read_memory_batch(&self, _: &str, _: u32, requests: &[(u64, usize)]) -> BatchResult {
        self.reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if self.failures_remaining.fetch_update(
            std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed,
            |n| n.checked_sub(1)).is_ok()
        {
            return Err(atfarm_device_adb::MemoryReadError::Transport("transient fixture read".into()));
        }
        let memory = self.bytes.lock().unwrap();
        let result = requests.iter().map(|&(address, size)| {
            assert!(size <= 16_384);
            if self.missing_once_address.compare_exchange(address,0,
                std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed).is_ok() {
                return None;
            }
            (0..size).map(|i| memory.get(&(address+i as u64)).copied()).collect()
        }).collect();
        drop(memory);
        let mut mutation = self.mutate_after_batch.lock().unwrap();
        if let Some((trigger, address, value)) = *mutation {
            if requests.iter().any(|&(address, _)| address == trigger) {
                self.word(address, value);
                *mutation = None;
            }
        }
        Ok(result)
    }
}

#[tokio::test]
async fn u143_root_lifecycle_pin_capacity_and_large_read_fail_closed() {
    let memory = Memory::default();
    let base = 0xA0000000;
    let reader = RamReader::new(&memory, "fixture", 1, base);
    assert!(roots::Roots::resolve(&reader, false).await.is_none());
    assert_eq!(memory.reads.load(std::sync::atomic::Ordering::Relaxed), 0);
    let core = 0x400000;
    memory.word(base+roots::CORE_RVA, core);
    memory.word(base+roots::TRACKER_RVA, 0);
    memory.write(u64::from(core)+0x273680, &[0; 0x24]);
    memory.word(u64::from(core)+0x273680, 0x800000);
    memory.word(u64::from(core)+0x273684, 0x810000);
    memory.write(0x800000, &[0; 8]);
    memory.word(0x800000, 0x820000);
    memory.word(0x800004, 2);
    memory.write(0x810000, &[0; 8]);
    memory.word(0x810000, 0x830000);
    memory.word(0x810004, 8);
    memory.word(u64::from(core)+0x2AD558, 0);
    memory.word(0x820004, 0x840000);
    memory.word(0x84009C, 2);
    memory.word(0x830008, 0x850000);
    let roots = roots::Roots::resolve(&reader, true).await.unwrap();
    assert_eq!(roots.self_npc, 0x850000);
    assert!(roots.unchanged(&reader).await);
    memory.word(0x84009C, 8); // index == capacity is not valid
    assert!(!roots.unchanged(&reader).await);
    assert!(super::roots::Roots::resolve(&reader, true).await.is_none());
    memory.write(0x900000, &vec![7; 56_440]);
    let (large, small) = tokio::join!(reader.read(0x900000, 56_440), reader.read(0x900000, 4));
    assert_eq!(large.unwrap().len(), 56_440);
    assert_eq!(small, Some(vec![7; 4]));
    let mut snapshot = atfarm_contracts::WorldSnapshot::empty(1, base, true, 0);
    memory.word(roots.player+0x19C, 152);
    memory.word(roots.self_npc+0x2E8, 900);
    memory.word(roots.player+0x1F8, 1000);
    memory.write(roots.player+0x42F4, &[0; 8]);
    memory.word(roots.player+0x3FB8, 123);
    inventory::read_balances(&reader, &roots, &mut snapshot).await;
    assert_eq!((snapshot.bag_weight, snapshot.bag_weight_max, snapshot.cash), (Some(152), Some(900), Some(1000)));
    memory.word(roots.player+0x19C, u32::MAX);
    inventory::read_balances(&reader, &roots, &mut snapshot).await;
    assert!(snapshot.bag_weight.is_none());
}

#[tokio::test]
async fn u163_combat_frame_retries_transport_and_retains_verified_normal_fallback() {
    use atfarm_contracts::game_state::CombatSkillSnapshot;
    let memory=Memory::default();
    let roots=roots::Roots{core:0x400000,player:0x500000,npc_pool:0x600000,
        npc_table:0x610000,npc_capacity:32,self_index:1,self_npc:0x700000,
        team_pool:None,tracker:None,scene:0x800000,subworld_set:None,guards:Vec::new()};
    memory.write(roots.self_npc+4,&[0;16]);
    memory.word(roots.self_npc+4,999);
    memory.word(roots.self_npc+0xC,202);
    memory.write(roots.player+0x430C,&[0;20]);
    memory.word(roots.player+0x430C,8);
    memory.word(roots.player+0x4310,147);
    memory.word(roots.player+0x431C,1);
    memory.write(roots.self_npc+0x323C,&[0;8]);
    memory.word(roots.self_npc+0x323C,43941);
    memory.word(roots.self_npc+0x3240,98825);
    memory.write(roots.self_npc+0xA88,&[0;8]); // B6 context cleared, target still alive.
    memory.write(roots.self_npc+0xC4,&[0;4]);
    memory.write(roots.self_npc+0x6E20,&[8,0]);
    memory.word(roots.self_npc+0x6F6C,0);
    let mut slots=vec![0;63*12];
    put(&mut slots,0,8); slots[4]=1;
    put(&mut slots,12,147); slots[16]=1;
    memory.write(roots.self_npc+skills::SKILL_LIST_OFFSET+0x34+12,&slots);
    memory.word(roots.npc_table+22*4,0x900000);
    memory.write(0x900004,&[0;0xD4]);
    memory.word(0x900004,10112); memory.word(0x90000C,202);
    memory.write(0x900290,&100i32.to_le_bytes().repeat(2));
    memory.write(0x90323C,&[0;8]); memory.word(0x90323C,44000); memory.word(0x903240,98825);
    memory.failures_remaining.store(1,std::sync::atomic::Ordering::Relaxed);
    let reader=RamReader::new(&memory,"fixture",1,0xA0000000);
    let cached=vec![CombatSkillSnapshot{skill_id:8,level:1,style:0,radius_mps:96}];
    let frame=skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap();
    assert!(frame.ram.coherent);
    assert_eq!(frame.context.dw_id,0);
    assert_eq!(frame.ram.targets[0].mps.x,44000);
    assert_eq!(frame.ram.skills,cached); // Missing active/passive metadata cannot erase valid normal.
    memory.missing_once_address.store(0x90323C,std::sync::atomic::Ordering::Relaxed);
    let frame=skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap();
    assert_eq!(frame.ram.targets.len(),1,"Missing target MPS retries the coherent frame immediately");
    assert_eq!(frame.ram.targets[0].mps.x,44000);
    let discovery = atfarm_contracts::MonsterSnapshot {
        npc_id:10112,npc_index:22,kind:0,map_id:202,hp:100,hp_max:100,
        ..Default::default()
    };
    let mut monsters = vec![discovery.clone()];
    frame.reconcile_monsters(&mut monsters);
    assert_eq!(monsters[0].pos_x,44000/256);
    memory.word(0x900010,1); // Same map, different subworld must never reach native combat.
    let frame=skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap();
    assert!(frame.ram.targets.is_empty());
    frame.reconcile_monsters(&mut monsters);
    assert!(monsters.is_empty(),"Discovery cannot retain a target excluded by fresh combat RAM");
    memory.word(0x900010,0);
    *memory.mutate_after_batch.lock().unwrap() = Some((0x900290,0x900010,1));
    let frame=skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap();
    assert!(frame.ram.targets.is_empty(),"Target subworld change during payload must retry");
    memory.word(0x900010,0);
    *memory.mutate_after_batch.lock().unwrap() = Some((0x900290,roots.self_npc+0x10,1));
    let frame=skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap();
    assert!(frame.ram.targets.is_empty(),"Own subworld change during payload must retry");
    memory.word(roots.self_npc+0x10,0);
    memory.word(0x90000C,203);
    assert!(skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap().ram.targets.is_empty());
    memory.word(0x90000C,202);
    memory.bytes.lock().unwrap().remove(&0x90323C);
    assert!(skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.is_none(),
        "Persistent unreadable MPS is unavailable, not a verified empty pool");
    memory.word(0x90323C,44000);
    memory.word(0x900294,0);
    let frame=skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap();
    let mut monsters = vec![discovery];
    frame.reconcile_monsters(&mut monsters);
    assert_eq!(monsters[0].hp,0,"Verified death must survive reconciliation");
    memory.word(0x900294,100);
    memory.word(0x900004,10113); // Recycled index must not borrow the previous exact position.
    let frame=skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap();
    assert!(frame.ram.targets.is_empty());
    memory.word(roots.npc_table+22*4,0);
    assert!(skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.unwrap().ram.targets.is_empty());
    memory.bytes.lock().unwrap().remove(&(roots.npc_table+22*4));
    assert!(skills::read_frame(&reader,&roots,&[(10112,22)],&cached).await.is_none(),
        "Unreadable pool pointer cannot prove absence");
    assert!(skills::read_frame(&reader,&roots,&[(10112,32)],&cached).await.is_none());
}

#[test]
fn u150_preserved_live_hp_mp_and_coordinate_chains() {
    let before: serde_json::Value = serde_json::from_str(include_str!("../../../../qa/verify-phase-b/baseline-invariants.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../../profiles/kht2/telemetry.json")).unwrap();
    let chains = before["protected_pointer_chains"].as_object().unwrap();
    assert_eq!(chains.len(), 6);
    for (name, chain) in chains { assert_eq!(&manifest["pointer_chains"][name], chain, "{name}"); }
    assert!(atfarm_contracts::WorldSnapshot::empty(1, 0, false, 0).has_pending_party_invite.is_none());
}

#[test]
fn u157_hunting_inventory_stack_receipts_expire_inside_post_kill_window() {
    let mut snapshot = atfarm_contracts::WorldSnapshot::empty(1, 0, true, 0);
    snapshot.map_id = Some(327);
    assert!(inventory::bag_refresh_interval(&snapshot) <= std::time::Duration::from_millis(350));
    snapshot.map_id = Some(100);
    assert_eq!(inventory::bag_refresh_interval(&snapshot), std::time::Duration::from_secs(15));
    snapshot.ktask_vars.insert(2968, 1714);
    assert_eq!(inventory::bag_refresh_interval(&snapshot), std::time::Duration::from_millis(350),
        "Inventory is scanned before ActiveMission projection, so raw task slots must drive freshness");
    snapshot.ktask_vars.clear();
    snapshot.ui_shop_open = true;
    assert_eq!(inventory::bag_refresh_interval(&snapshot), std::time::Duration::from_millis(350));
}

#[test]
fn u159_native_active_skill_is_distinct_from_bar_shortcut_and_requires_level() {
    let mut bytes = vec![0; 16];
    put(&mut bytes, 0, 8);
    put(&mut bytes, 4, 8);
    put(&mut bytes, 8, 1);
    put(&mut bytes, 12, 1);
    assert_eq!(skills::parse_active_bindings(&bytes), (Some(8), Some(8)));
    // A bar displaying 147 cannot change this native observation.
    put(&mut bytes, 0, 147);
    assert_eq!(skills::parse_active_bindings(&bytes).1, Some(147));
    put(&mut bytes, 12, 0);
    assert_eq!(skills::parse_active_bindings(&bytes).1, None);
    put(&mut bytes, 0, 65_536);
    put(&mut bytes, 12, 1);
    assert_eq!(skills::parse_active_bindings(&bytes).1, None);
    assert_eq!(skills::parse_active_bindings(&bytes[..12]), (Some(8), None));
}

#[tokio::test]
async fn u158_terrain_retries_fresh_reads_and_retains_unknown_on_persistent_failure() {
    use std::sync::atomic::Ordering;
    let memory = Memory::default();
    let roots = roots::Roots {
        core:0x400000, player:0x800000, npc_pool:0x810000, npc_table:0x820000,
        npc_capacity:16, self_index:0, self_npc:0x830000, team_pool:None, tracker:None,
        scene:0x900000, subworld_set:None, guards:vec![],
    };
    memory.write(roots.self_npc+0x0C, &[0; 8]);
    memory.word(roots.self_npc+0x0C, 327);
    memory.write(roots.scene+0x1C, &[0; 8]);
    let slots = terrain::scene_slot(roots.scene, -3, -3).unwrap();
    memory.write(slots, &[0; 49*4]);
    memory.word(slots+24*4, 0xA00000);
    memory.write(0xA00000, &[0; 0x868]);
    let reader = RamReader::new(&memory, "terrain-fixture", 1, 0xB0000000);
    let mut cache = terrain::TerrainCache::default();
    memory.failures_remaining.store(1, Ordering::Relaxed);
    let observed = terrain::read(&reader, &roots, &mut cache).await.unwrap();
    assert!(observed.consistent);
    assert_eq!(observed.regions.len(), 1);
    assert_eq!(observed.map_id, 327);
    memory.failures_remaining.store(3, Ordering::Relaxed);
    assert!(terrain::read(&reader, &roots, &mut cache).await.is_none(),
        "Cached static cells cannot establish a fresh coherent snapshot");
}

#[tokio::test]
async fn u144_city_players_are_the_nearest_twelve_across_the_loaded_pool() {
    let memory = Memory::default();
    let roots = roots::Roots {
        core:0x400000, player:0x800000, npc_pool:0x810000, npc_table:0x820000,
        npc_capacity:16, self_index:0, self_npc:0x830000, team_pool:None, tracker:None,
        scene:0x900000, subworld_set:None, guards:vec![],
    };
    memory.write(roots.npc_table, &[0; 64]);
    for i in 1..16u32 {
        let ptr = 0xA00000 + u64::from(i)*0x10000;
        memory.word(roots.npc_table+u64::from(i)*4, ptr as u32);
        let mut header = vec![0; 0xD8];
        put(&mut header, 4, i as i32+1000);
        put(&mut header, 0x0C, 100);
        header[0x71] = 5; header[0x72] = 16;
        put(&mut header,0xD4,5);
        let name = format!("Player{i}");
        header[0x44..0x44+name.len()].copy_from_slice(name.as_bytes());
        memory.write(ptr, &header);
        memory.word(ptr+0x323C, (180+16-i)*256);
        memory.word(ptr+0x3240, 176*512);
        memory.word(ptr+0x6F6C, 0);
    }
    let reader = RamReader::new(&memory, "city-fixture", 1, 0xA0000000);
    let players = npcs::read_city_players(&reader, &roots, 100, (180,176)).await.unwrap();
    assert_eq!(players.len(), 12);
    assert_eq!(players.first().unwrap().npc_index, 15);
    assert_eq!(players.last().unwrap().npc_index, 4);
    assert!(players.windows(2).all(|pair| pair[0].pos_x <= pair[1].pos_x));
}
